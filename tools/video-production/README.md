# Production vidéo réutilisable par les agents

Pour les images générées par modèle, lire la [règle Google Flow](../../memory/agents/03-video-capcut-medias.md#génération-dimages--google-flow-obligatoire), puis le [skill dédié](../../.agents/skills/google-flow-images/SKILL.md). Le [guide de pilotage](../../native/track-content-desktop/docs/google-flow-images.md) documente `agent-control.mjs flow-inspect` dans le navigateur du logiciel.

## Hub média partagé

Les binaires image, audio et vidéo résident sous `medias/<folderId>/`, sur la racine du worktree principal, partagée avec les worktrees secondaires. `TRACK_CONTENT_MEDIA_ROOT` peut fournir un autre chemin absolu identique dans tous les worktrees. Le [résolveur](../media-path-resolver.mjs) fournit les catégories et crée l’arborescence; `.gitignore` local ignore les binaires tout en gardant les manifestes JSON suivis. Les reçus, rapports, sous-titres et manifestes de tâche restent dans `project/<folderId>/production/`.

La migration exige un aperçu explicite, puis l’action protégée par le gestionnaire de scripts :

```powershell
pnpm run agent:scripts -- run media.hub-migration-preview --project-id projet-<id> --input localProjectId=00000016
pnpm run agent:scripts -- approve-run media.hub-migration-apply --project-id projet-<id> --approval-text "Autorisation explicite de migrer les médias du projet vers le hub partagé." --input localProjectId=00000016
```

Le second parcours exige CapCut fermé et le verrou `capcut-write`. Il copie les médias, vérifie les hash SHA-256, sauvegarde et re-lie les seuls brouillons CapCut qui les référencent, met à jour les chemins des reçus et manifeste puis vérifie les destinations. En CLI directe, `pnpm run media:hub-migrate -- --project 00000016 --dry-run` reste un aperçu sans écriture; toute application passe par `media.hub-migration-apply`.

> **Cible officielle : PixiJS 8 / WebGL 2 + WebCodecs**, selon le [contrat moteur et ses portes de migration](../../memory/agents/08-remotion-hyperframes.md). Le renderer spécialisé `video.pixi-storyboard-render` anime les storyboards d’images fixes avec PixiJS, puis WebCodecs H.264; la première sortie validée est celle du projet `00000013`. Le Studio conserve un choix explicite de moteur par composition : PixiJS est le défaut, HyperFrames 0.8.41 est une cible alternative intégrée au runner Studio. Les workflows HyperFrames des anciens outils restent historiques; leurs runners qui démarrent un navigateur autonome doivent être adaptés avant réutilisation. Le contexte navigateur suit [07 — collaboration et navigateur autorisé](../../memory/agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé).

### Moteur de Composition — Studio **Texte & audio**

Le dispatcher natif choisit le moteur indiqué par `render_engine` dans le manifeste schéma 8 : `pixi_webcodecs` ou `hyperframes`. Il ne remplace jamais une cible par l’autre en cas d’erreur. L’adaptateur HyperFrames génère un projet local depuis la Composition, vérifie les assets par chemin et SHA-256, exécute `hyperframes check` puis `render`, mixe la voix, la musique, les effets et l’audio source vidéo avec FFmpeg local, et vérifie le MP4 H.264/AAC avec FFprobe. Les aperçus suivent le profil de coût (côté court maximal de 360/450/540 px), restent limités à 30 secondes et 120 instants. La vitesse vidéo variable et les compositions dépassant 48 clips audio, 128 éléments motion ou 4 000 clés sont refusées explicitement.

Le runner, le dispatcher et les tests déterministes sont intégrés aux sources et à la liste de fichiers du paquet. Le 2 novembre 2026, un smoke synthétique avec le runtime installé a produit un MP4 H.264/AAC de 2 s, 60 images à 30 i/s et deux pistes audio; FFprobe et le décodage complet ont réussi. La revue visuelle du build natif, l’aperçu CEF de Studio et un export représentatif restent à qualifier. Voir [le contrat moteur](../../memory/agents/08-remotion-hyperframes.md) et [le parcours agent-first](../../native/track-content-desktop/docs/agent-first-cli.md#atelier-texte--audio).

## Storyboard fixe : rendu PixiJS/WebGL 2

Le script `tools/pixi-storyboard-render.mjs` lit les images et bandeaux SVG d’un manifeste de storyboard sous `project/<id>/production/`, puis vérifie l’approbation courante de ses frames dans le Studio. Il ouvre une page locale éphémère dans le navigateur intégré autorisé, charge les images, calcule chaque frame par son index, applique le mouvement de caméra et les particules, puis encode 60 i/s avec WebCodecs. Le MP4 silencieux est muxé sans réencodage par FFmpeg et contrôlé avec FFprobe et un décodage complet. Le lecteur final utilise une copie Blob locale pour rester seekable après la fermeture du serveur.

### Aperçu local puis rendu final

Ce renderer calcule les images sur le PC. Le manifeste garde les dimensions logiques de composition; le runner réduit uniformément la sortie d’aperçu lorsque son petit côté dépasse 360 px, sans agrandir une source plus petite. Les images sources restent intactes. Après satisfaction avec l’aperçu, recalculer le master depuis les mêmes sources en **1920 × 1080 à 60 i/s** en paysage ou **1080 × 1920 à 60 i/s** en portrait. Ne jamais agrandir le MP4 d’aperçu pour en faire le master. Les sites et services qui calculent leurs images ou vidéos dans le cloud ne sont pas concernés par cette réduction locale; leur qualité se règle dans le service.

Limite actuelle : le manifeste PixiJS fournit les dimensions logiques de composition, sans paramètre nommé `quality=preview|final`, et l’action est enregistrée comme un rendu d’aperçu. Les côtés source doivent mesurer de 2 à 1920 px; la sortie est arrondie aux dimensions paires, sans agrandissement, et plafonnée à 360 px côté court. Les paliers 144p, 240p et 360p sont disponibles en portrait ou en paysage lorsque les dimensions logiques du manifeste le permettent. Conserver les sorties de cette action identifiées comme aperçus jusqu’à l’ajout d’un profil final distinct.

Prévisualiser le plan et les chemins autorisés :

```powershell
pnpm run video:pixi-storyboard -- plan video.pixi-storyboard-render --input projectId=projet-<id> --input manifestPath=project/<id>/production/pixi-preview/manifest.json
```

Après validation de la planche, lancer le rendu protégé :

```powershell
pnpm run video:pixi-storyboard -- approve-run video.pixi-storyboard-render --project-id projet-<id> --approval-text "Autorisation explicite de rendre l’aperçu muet." --input projectId=projet-<id> --input manifestPath=project/<id>/production/pixi-preview/manifest.json
```

Le registre limite ce renderer à 90 s, 60 i/s et 1920 px par côté source, puis réduit uniformément toute sortie plus grande que 360 px côté court. Il exige une planche courante approuvée et un manifeste explicitement muet. Pour son premier rendu qualifié, le projet `00000013` a produit 24,00048 s à 640 × 360, 60 i/s nominales, 1 440 images, H.264 Constrained Baseline, sans audio; le rapport est dans `production/pixi-preview/renders/`. La moyenne FFprobe peut différer très légèrement de 60 à cause des timestamps H.264 entiers en microsecondes; le contrôle vérifie séparément la cadence nominale, la moyenne et le nombre d’images.

## Chemin existant : rendu Canvas 2D/WebCodecs piloté par manifeste

La décision GPU du 19 octobre 2026 ne modifie ni le format de manifeste ni les commandes ci-dessous. Il faut adapter explicitement le chargement local de PixiJS, le contrat de scène et de temps, le précontrôle GPU, la capture vers WebCodecs et les reçus avant de qualifier ce chemin comme renderer PixiJS. Ne pas renommer un ancien reçu ou remplacer son contexte 2D par WebGL sans cette adaptation.

La résolution et la cadence attendues suivent la [politique de rendu du fichier 03](../../memory/agents/03-video-capcut-medias.md#résolution-des-rendus-de-travail-et-du-rendu-final). État actuel : `tools/canvas-webcodecs-render.mjs` accepte `quality=preview|final`; les dimensions logiques du manifeste doivent être paires et comprises entre 2 et 3840 px par côté pour un aperçu, ou entre 360 et 3840 px pour un rendu final. `preview` conserve le ratio, ne fait pas d’agrandissement et plafonne le petit côté à 360 px. `final` reprend les dimensions et la cadence du manifeste sans imposer à lui seul le profil de livraison. Le runner garantit donc le plafond de travail, mais ne choisit pas encore entre les paliers 144p, 240p et 360p prescrits. Vérifier les dimensions effectives avant calcul et ne jamais agrandir un aperçu.

Le script partagé `video.canvas-webcodecs-manifest-render` rend la composition JavaScript propre au projet dans Canvas 2D, encode les images avec WebCodecs H.264, ajoute la narration AAC et vérifie le MP4 complet. `tools/canvas-desktop-browser.mjs` utilise par défaut la cible CEF windowless native `CanvasRenderer`, indépendante de la page **Outils** et de sa navigation. Le mode `cef_osr` via CanvasRenderer CEF windowless est le seul chemin pris en charge; le mode iframe historique a été retiré. OSR exige un runtime déclarant `offscreen_renderer: true`; il reste isolé et caché au repos, et échoue clairement si cette capacité manque. La surface `editing_studio` héberge le lecteur `/player`; elle ne sert pas au calcul Canvas. Aucun navigateur autonome n’est lancé. Le manifeste se trouve sous `project/<id>/production/`, et tous ses chemins d’entrée restent confinés au dossier canonique du projet. Il décrit `format: "track-content-canvas-webcodecs-manifest"`, `schemaVersion: 1`, `projectId`, `composition` (`.js` ou `.mjs` autonome), `audio`, `output` (`width`, `height`, `fps`, `durationSeconds`) et `assets` (jusqu’à huit images PNG/JPEG/WebP ou vidéos MP4/WebM, avec `id`, `type`, `path`, `sourceUrl`, `author` et `license`). La composition exporte `renderFrame(ctx, frameIndex, timeSeconds, assets, config)`; un asset image expose `image`, un asset vidéo expose `element`, `durationSeconds` et `await seek(timeSeconds)`. FFmpeg sert au mux et aux contrôles. L’aperçu garde le ratio et plafonne le petit côté à 360 px; employer `config.width`/`config.height` ou une transformation de contexte pour l’échelle.

Avant d’encoder un MP4, le runner vérifie auprès de SQLite Desktop que toutes les scènes ont une image, que les corrections sont résolues, que l’approbation porte sur la révision courante et que les fichiers approuvés gardent leurs empreintes. Il relit cette autorisation pendant l’encodage et avant de publier le résultat. Une correction ou une nouvelle version invalide l’autorisation et arrête le rendu en cours. Pour obtenir une image de conception sans MP4 ni narration, exécuter une seule frame de la même composition :

```powershell
pnpm run video:canvas-styleframe -- approve-run video.canvas-webcodecs-styleframe --project-id projet-<id> --approval-text "Autorisation de préparer cette frame PNG de conception." --input projectId=projet-<id> --input manifestPath=project/00000009/production/canvas-webcodecs/manifest.json --input frameIndex=48
```

Le PNG horodaté est enregistré dans `production/design-frames/canvas-export/`, avec un JSON qui fixe les empreintes de la composition, du manifeste et des assets. L’autorisation de préparer la production ou sa correction permet ce calcul et le dépôt pour revue via les entrées du registre autorisées par conversation. Le PNG est ensuite remis au Studio par le parcours de dépôt ci-dessous; le rendu d’animation garde la validation de planche.

Après avoir vérifié le manifeste et obtenu les validations éditoriales nécessaires, lancer uniquement par le gestionnaire protégé :

```powershell
pnpm run video:canvas-render -- approve-run video.canvas-webcodecs-manifest-render --project-id projet-<id> --approval-text "Autorisation explicite de rendre la composition Canvas/WebCodecs du projet." --input projectId=projet-<id> --input manifestPath=project/00000009/production/canvas-webcodecs/manifest.json --input quality=preview
```

Remplacer `preview` par `final` pour la définition de sortie complète. Le script exige le bail partagé `heavy-render`, la surface CEF windowless `CanvasRenderer` active du Desktop, les binaires locaux FFmpeg/FFprobe, une narration audio présente et l’identité `projectId`/`draftId` vérifiée dans `Info.md`. Il écrit des fichiers au nom unique dans les artefacts Desktop et sous `production/canvas-webcodecs/renders/`.

## Dépôt de revue dans le Studio ouvert

Préparer un [manifeste de revue v2](studio-review-manifest.example.json) sous `project/<id>/production/`, avec le `projectId` exact, `agentId`, `view` et les listes `scenes`/`videos`. Chaque scène, ordonnée de 1 à N, contient exactement douze objets `frames`, ordonnés de 1 à 12. Chaque frame porte son image locale et ses propres champs `intent`, `visualRationale` et `motionPlan`; les douze fichiers de la scène doivent avoir des empreintes différentes. Les MP4 portent `name` et `path`; un même nom de rendu maintient une chaîne de versions. Les chemins médias sont relatifs au projet. `sha256` peut figer chaque entrée; il est recalculé et vérifié avant dépôt. Les anciennes listes à une image par scène doivent être complétées avant de pouvoir produire une planche approuvable.

```powershell
pnpm run video:studio-publish -- approve-run video.studio-review-publish --project-id projet-<id> --approval-text "Reprendre ici la demande de production ou de correction déjà autorisée par l’utilisateur." --input projectId=projet-<id> --input manifestPath=project/<dossier>/production/studio-review.json
```

Le script appelle les contrats natifs `editing-studio design plan/present` et `editing-studio present`, utilise le budget de l’indexeur média natif et conserve les demandes exactes par frame dans `<manifest>.studio-requests/`. Leur rejeu rend les mêmes reçus sans ajouter de versions. Les frames dont l’image et les indications sont déjà courantes sont conservées; les vidéos identiques déjà publiées sont réutilisées après vérification du fichier stocké. Ajouter une vidéo ne réécrit donc pas une planche identique. Le fingerprint lie le JSON et les fichiers; un fichier changé devient une autre proposition. `<manifest>.studio-receipt.json` contient le nombre de frames, la révision de planche, `canApprove`, et le reçu live d’affichage. Un défaut d’affichage après dépôt est signalé séparément avec `published:true`.

`node native/track-content-desktop/agent-control.mjs studio <projectId> design` montre la planche; remplacer `design` par `frame`, `video` ou `timeline` pour la vue voulue. La commande utilise le registre canonique, même sans import des anciennes données métier. Relire `status.state.studio` et vérifier la capture. Pour suivre la décision et les corrections, utiliser `editing-studio design require-approved`, `design events/comments/corrections` et les contrats de versions vidéo. Ces dépôts passent pendant l’ouverture du logiciel; la relance concerne uniquement le chargement d’un nouveau binaire Rust.

Après que le master est rendu et vérifié, publie-le au projet canonique via le workflow ci-dessus. La publication seule ne remet pas le lecteur à jour : dans **Bibliothèque → Rendus**, sélectionne le rendu que tu viens de déposer, puis reste sur **Lecteur vidéo**. Vérifie que le projet et le nom du nouveau rendu sont exacts, que la version affichée est la dernière version publiée et que la vidéo est chargée avec son cadrage intact. Pour une vidéo verticale, l’image doit être ajustée sans étirement ni recadrage. Consigne le chemin local, l’identifiant de version du reçu et le contrôle du lecteur dans la revue qualité du projet. C’est la dernière étape de la remise.

## Création et correction d’identité des productions

`pnpm run project:dossiers -- preview --title "Titre exact"`, puis `create` avec le même titre et les faits connus, utilisent le gestionnaire canonique journalisé. Le gestionnaire démarre/attache les services et vérifie la projection Desktop avant succès; une interruption se reprend avec le même titre. Les commandes natives équivalentes sont `projects preview-create "Titre exact"` et `projects create "Titre exact" --confirm`.

Pour une correction de titre explicitement autorisée : `pnpm run project:capcut-title -- --folder 00000003 --expected-title "Ancien titre observé" --title "Titre canonique"` prépare l’aperçu; ajouter `--apply` applique la correction. Le script enregistré `project.capcut-title-reconcile` vérifie les identités dossier/D1/CapCut, exige CapCut fermé, sauvegarde les JSON, ne change que les titres et relit l’inventaire. Relancer ensuite `projects sync`, `project:dossiers -- index` et `project:registry-audit`.

Ce guide accélère l’assemblage de clips locaux dans CapCut. Les animations, captures, séquences générées, vidéos déjà disponibles et narrations restent des choix propres à chaque projet; le manifeste et l’export CapCut sont communs. Le préflight vérifie Node, Python, FFmpeg, FFprobe, OTIO et les adaptateurs CapCut; aucun autre éditeur n’est requis.

Le catalogue global, les raccourcis et les règles d’ajout de commandes se trouvent dans [`scripts/README.md`](../../scripts/README.md). Après lecture des consignes, lancer `pnpm run scripts:preflight` pour auditer les liaisons Studio / CapCut et vérifier les outils vidéo avant la préparation.

## Recherche de B-roll et repérage timecodé

Lire le [guide agent de recherche média](../../memory/agents/10-recherche-medias-broll.md) avant de chercher ou d’importer un média. Il contient la matrice des sources, les limites de licence, le format du relevé par beat et les exemples de demandes Sites. La [galerie locale des neuf médias testés et des transcriptions](../../work/media-research-tests/review/gallery.html) permet de comparer les résultats réels.

Pour les vidéos stock, employer **Sites et médias → Pixabay** quand le précontrôle de sa clé est `ready`; un vrai appel API et un téléchargement sont consignés dans le rapport d’essai. Pexels fonctionne par son site public même sans clé API; l’émission de nouvelles clés Pexels est actuellement suspendue. Mixkit et Coverr disposent aussi de parcours de téléchargement public vérifiés. Les secrets ne vont jamais dans un fichier du dépôt.

Pour une image fixe sans clé : `pnpm run video:openverse-search --query "blue ocean waves" --license cc0,pdm --limit 8`. Avec pnpm 10, ne pas ajouter de séparateur `--` entre le script et ses options : il est transmis au programme et invalide la recherche. Après choix d’un UUID, créer le manifeste sous `project/<folderId>/production/` avec `--pick <uuid> --manifest project/<folderId>/production/openverse.json`, puis lancer `pnpm run video:media-research --manifest <manifeste> --local-project-id <folderId> --acquire`. Le binaire est enregistré sous `medias/<folderId>/01_sources/images/`; le reçu, les rapports et la galerie restent textuels. Openverse ne vérifie pas l’exactitude de ses données de licence et ses conditions réservent la possibilité de frais pour les usages commerciaux ou intensifs : toujours vérifier la page d’origine et relire les [conditions actuelles](https://github.com/WordPress/openverse/blob/main/documentation/terms_of_service.md) avant un usage commercial régulier.

Coverr a été testé depuis sa page publique : l’asset affiche **Free Commercial Rights** et son lecteur public expose un MP4 720p. Le manifeste `provider: "coverr"` peut reprendre une URL du lecteur `cdn.coverr.co/videos/.../720p.mp4`; le téléchargeur du projet vérifie l’hôte et la structure du chemin. La [licence publique Coverr](https://coverr.co/license) autorise l’usage commercial gratuit. Le MCP Coverr n’est pas connecté : il requiert une clé récupérée sur [Coverr Developers](https://coverr.co/developers), et les pages officielles API divergent encore sur le commercial; garder le parcours public pour un montage publié tant que ce conflit n’est pas levé. Le guide agent contient le bloc Codex exact à activer plus tard avec une clé protégée; les fonctions de génération MCP consomment des crédits et sont exclues du flux.

Pour choisir le chemin selon les accès disponibles et limiter les recherches, aperçus et téléchargements, consulter sa section **Méthode recommandée pour aller vite, gratuitement**. Elle distingue le parcours public testé immédiatement utilisable et le parcours API officiel conseillé lorsque les clés sont déjà configurées.

Pour les B-rolls vidéo API, le chemin structuré reste **Track Content Desktop → Sites et médias → Pixabay**; Pexels est tenté seulement si une clé existante passe le précontrôle. La CLI fermée expose **sites catalog**, **sites preflight**, **sites submit** et **sites task**; les demandes utilisent **media.search**, puis **media.download** sur le résultat choisi. Pour une image fixe, employer le script Openverse, qui n’est pas un MCP Sites et n’accepte que les licences configurées. Pour Coverr/Mixkit, relever l’URL depuis la page publique et l’ajouter au manifeste. Les clés restent dans le Gestionnaire d’informations d’identification Windows. Le guide natif [sites-integration.md](../../native/track-content-desktop/docs/sites-integration.md) décrit les demandes Sites, sorties, reçus et limites de téléchargement.

Un résultat `available_with_api_key` dans le catalogue confirme l’adaptateur, pas la présence de la clé. Lire le précontrôle réel avant de soumettre une recherche; les blocages initiaux sont dans le [précontrôle du 12 octobre 2026](../../memory/2026-10-12/broll-preflight-and-capcut-registry-repair.md), les premiers téléchargements/transcriptions dans le [rapport du 12 octobre](../../memory/2026-10-12/broll-real-acquisition-and-transcripts.md), et les nouveaux essais Openverse/Coverr dans le [rapport du 13 octobre](../../memory/2026-10-13/openverse-coverr-acquisition.md).

Pour transcrire et minuter une vidéo locale autorisée déjà présente dans le brouillon CapCut lié, consulter le module **Paroles et transcription** avec **tool speech**, choisir une source explicite, lire les segments et corriger les timecodes avant de préparer une coupe. **speech.analyze** est une analyse locale supervisée qui exige son précontrôle et sa confirmation Desktop; elle ne télécharge pas de vidéo YouTube et ne modifie pas la timeline source.

Les essais du 12 octobre 2026 ont utilisé des outils Web/MCP et le navigateur contrôlé Codex. L’exécution actuelle suit [07 — navigateur autorisé](../../memory/agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé). Les parcours publics Pexels, Pixabay, Mixkit et Coverr ont récupéré de vrais fichiers; Openverse a servi une image CC0 déclarée, dont la licence doit être vérifiée sur la source. La transcription YouTube historique a été exportée par `content.exportYouTubeTranscript`; une coupe Sintel utilise ensuite le fichier et les SRT officiels Blender. Clip.Cafe reste `reference_only` pour les tests personnels; ses téléchargements ne confèrent pas de droits de publication. Une clé API absente ne bloque que la route API concernée.

Pour les archives documentaires, musées CC0, NASA, Internet Archive, Library of Congress et icônes SVG sans clé ni navigateur externe :
- **Pipeline batch unifié A-roll & B-roll (`video.scene-media-acquire`)** : `pnpm run video:scene-media --project-id <projet-... | folderId> [--query "<action sujet cadrage>" | --scenes-file <scenes.json> | --from-routing <routing.json>] [--role b_roll|a_roll] [--prefer video|image] [--duration-sec 5] [--batch-name <nom>]`. Cet orchestrateur enchaîne automatiquement Pixabay Vidéo/Photo API en CLI directe (`track-content-desktop.exe --compact sites submit <req.json> --execute-now`, sans exiger la fenêtre Desktop ouverte), les archives vidéo/photo gratuites (`wikimedia`, `nasa`, `internet-archive`, `loc`, `met-museum`, `art-institute-chicago`), la découpe courte HTTP Range + `PySceneDetect` mono-plan (`tools/scene_media_processor.py`), la déduplication perceptuelle `pHash` (images + vidéos), le dépôt dans `medias/<folderId>/01_sources/{b-roll,images}/`, la table des crédits juridiques et une planche-contact PNG de contrôle.
- `pnpm run video:archive-search --provider <wikimedia|internet-archive|nasa|met-museum|art-institute-chicago|iconify|wikipedia|loc> --query "<termes>" [--kind image|video|svg] [--pick <id1,id2> --manifest project/<folderId>/production/<nom>.json [--append] | --output-svg medias/<folderId>/01_sources/images/<nom>.svg]`
- Pour le traitement média permanent en Python (`.venv-web-research`) : `.venv-web-research\Scripts\python.exe tools/scene_media_processor.py <clip-video|clean-aroll|inspect-sheet> ...` (remplace tout script Python jetable dans `%TEMP%`).
- Pour la recherche web (`ddgs` + `trafilatura`), les transcriptions YouTube (`yt-dlp` + `youtube-transcript-api`), le pHash et la détection de scènes : initialiser `.venv-web-research` avec `pnpm run video:web-research-setup`, puis exécuter `.venv-web-research\Scripts\python.exe tools/web_research_py.py <yt-search|yt-info|yt-transcript|web-search|web-extract|image-phash|scene-detect> ...`.
- Les skills complets pour les agents sont sous `.agents/skills/tc-domain-media-research/references/`, exposés également dans **VUES DU STUDIO → Visuels → Skills**.

Les commandes enregistrées **video.media-research-review** et **video.media-research-gallery** contrôlent les médias sélectionnés et ouvrent leur galerie locale. Raccourcis : `pnpm run video:media-research --manifest <recherche.json> --local-project-id <folderId>` (ajouter `--acquire` pour les fichiers manquants depuis des URL publiques observées), puis `pnpm run video:media-gallery --manifest <recherche.json>`. Le [manifeste d’acquisition v1](media-acquisition-manifest.example.json) complète le relevé éditorial par beat. L’outil produit dimensions, durées, SHA-256, aperçus, SRT structurés et propositions de coupes sous ordonnanceur; les binaires et aperçus sont dans le hub, les rapports restent textuels et CapCut n’est pas modifié. La galerie sert uniquement les fichiers du rapport sur 127.0.0.1:3777 et reste accessible tant que son processus tourne.

## Synchronisation d’une narration Edge TTS dans CapCut Desktop — ancien parcours natif archivé

L’ancienne page native **Voix · Nettoyage et narration**, qui exposait ce parcours de synchronisation, a été supprimée le 10 novembre 2026 avec son interface. Cette section est conservée comme archive de l’ancien parcours Desktop.

La page native a disparu, mais les scripts `audio.capcut-sync-preflight` et `audio.capcut-sync-apply` restent déclarés dans le registre. Attention : le service contrôle l’intégrité des artefacts et la confirmation Desktop de l’action, mais ne vérifie pas lui-même que le résultat est une narration plutôt qu’une audition ni qu’une décision d’écoute approuvée est associée à cet artefact. L’agent doit vérifier ces deux points auprès de l’utilisateur avant toute synchronisation; la confirmation générique de l’action ne constitue pas une preuve d’écoute. Une garde persistée propre à l’artefact reste à implémenter.

## Parcours rapide

1. Lire `AGENTS.md`, `memory/agents/INDEX.md` et la page thématique applicable, puis `project/AGENTS.md`, `project/Index.md`, `memory/index.md` et la mémoire vidéo correspondante.
2. Préparer les MP4 dans `medias/<folderId>/04_rendus/master_1080p/` (ou dans une autre catégorie du hub si le type de rendu l’exige). Le manifesteur trie les noms naturellement (`scene-2.mp4` avant `scene-10.mp4`). Utiliser 1080 × 1920 pour 9:16 ou 1920 × 1080 pour 16:9, à 30 i/s.
3. Générer le manifeste depuis l’identité déjà vérifiée dans `Info.md` :

   ```powershell
   pnpm run agent:scripts -- approve-run video.capcut-manifest --project-id projet-<id> --approval-text "Autorisation explicite de préparer le manifeste du projet." --input projectId=projet-<id> --input localProjectId=00000008 --input mediaDirectory=04_rendus/master_1080p --input format=16:9 --input trackName="Track Content · Sujet · Montage"
   ```

   `--project` est l’identifiant local du dossier. Le dossier média est relatif à `medias/<folderId>/`. Le script mesure chaque flux vidéo avec `ffprobe` et crée `project/00000008/production/capcut-manifest.json`; les clips y sont désignés par leurs chemins sous le hub. Pour raccourcir volontairement un clip, diminue `durationSeconds` en conservant `sourceDurationSeconds`; le segment sera coupé à cette durée depuis son début. Ajoute `--dry-run` pour prévisualiser les valeurs sans écrire. Si le manifeste existe déjà, l’outil s’arrête; après contrôle, `--replace` permet explicitement de le régénérer.

4. Fermer CapCut puis lancer l’assemblage protégé pour le même `projectId` :

   ```powershell
   pnpm run agent:scripts -- approve-run capcut.production-export --project-id projet-<id> --approval-text "Autorisation explicite d’ajouter cette production au brouillon CapCut lié." --input projectId=projet-<id> --input manifestPath=project/00000008/production/capcut-manifest.json
   ```

5. Lire le rapport JSON de sortie, puis ouvrir le brouillon CapCut du projet et relire la nouvelle piste avant l’export final natif.

Pour une vidéo qui n’est pas encore dans le brouillon CapCut, `video.reference-contact-sheet` produit une planche de 12 captures à cinq secondes d’intervalle depuis un MP4 du dossier canonique. Sans chemin source explicite, l’unique MP4 à la racine sert de référence; la source n’est jamais modifiée, l’action réserve `heavy-render`, et le JPEG est écrit dans `production/` après approbation.

## Contrôles pris en charge

- Titre exact, `projectId` et `draftId` tirés de `Info.md` et comparés au brouillon CapCut sélectionné.
- Format 9:16 ou 16:9; le canevas ne peut changer automatiquement que si aucune piste ne contient de segment et qu’aucun matériel média n’est présent.
- De 1 à 100 MP4, ordre de scène et durées variables; le total doit correspondre au manifeste.
- Résolution, cadence, durée et présence audio vérifiées sur les fichiers réels avec `ffprobe`.
- CapCut fermé, schéma 360000 pris en charge, canevas vertical 9:16 correspondant, piste au nom unique.
- Copie dans le dossier média interne du brouillon, une seule nouvelle piste ajoutée après la fin de la timeline existante, contrôle des miroirs, snapshots et restauration en cas d’échec.

## Planches de captures dans Track Content Desktop

Le module `captures` ne reçoit aucun chemin média arbitraire. Il reprend les réglages `/tools` — intervalle (`0,1` à `300` secondes) ou détection de scène, et 4, 6 ou 9 captures par planche — en sélectionnant une vidéo déjà présente dans le brouillon CapCut lié au projet Desktop. Le titre Studio/CapCut et la liaison persistante sont contrôlés avant la lecture. Les fichiers source restent inchangés; les stocks CapCut XOR sont décodés en temporaire pour FFmpeg puis supprimés.

Depuis l’application native, ouvrir `Captures`, actualiser les vidéos CapCut, sélectionner une source, précontrôler les réglages et confirmer le rendu. Les commandes fermées disponibles sont :

```powershell
track-content-desktop.exe captures sources <project-id>
track-content-desktop.exe captures resolve-source <project-id> <media-id>
track-content-desktop.exe captures preflight <request.json>
```

Pour précontrôler depuis la CLI sans lancer de traitement, créer une demande JSON après avoir choisi la vidéo et relu les paramètres dans Desktop :

```json
{
  "schema_version": 1,
  "project_id": "project-id",
  "media_id": "media-id",
  "mode": "interval",
  "interval_seconds": 2,
  "captures_per_sheet": 6
}
```

Lancer ensuite `track-content-desktop.exe captures preflight capture-request.json`. Cette commande reste en lecture seule. Le rendu s’effectue depuis la GUI Desktop après confirmation de la sélection et des réglages; le moteur revalide alors le média et le titre exact, puis utilise le registre allowlisté et le bail partagé. Les JPEG et le rapport JSON sont écrits sans écraser une sortie existante dans `%LOCALAPPDATA%\TrackContent\Desktop\artifacts\captures`; timeline, brief, empreinte et opération SQLite restent liés au projet/média sélectionné.

## Animation des captures CapCut dans Track Content Desktop

Le module natif `frame-animation` réutilise le service CapCut existant. Il inspecte les vidéos lisibles et leurs occurrences visibles dans le `draftId` déjà lié au `projectId`, puis permet trois modes (une source, sortie multi-sources, ou une sortie par source), la densité automatique ou manuelle (30–150 images), la durée (1–5 s), l’audio et les six mises en page avec leurs paramètres de mouvement, transition, couleur et espacement. Il ne choisit jamais un média ou un brouillon implicitement.

Le catalogue CLI fermé expose les actions `capcut.frame-animation-inspect`, `capcut.frame-animation-preflight`, `capcut.frame-animation-capture`, `capcut.frame-animation-render` et `capcut.frame-animation-insert`. Par exemple, une inspection et son plan passent par le gestionnaire partagé :

```powershell
pnpm run capcut:frame-animation -- plan capcut.frame-animation-inspect --input projectId=00000008 --input draftId=ID_DU_BROUILLON --input 'projectTitle=Titre exact'
pnpm run capcut:frame-animation -- run capcut.frame-animation-inspect --project-id 00000008 --input projectId=00000008 --input draftId=ID_DU_BROUILLON --input 'projectTitle=Titre exact'
```

Le précontrôle est sans rendu et prend les mêmes identifiants plus `mediaIds` (tableau JSON), `mode`, `captureDensity`, `captureCount`, `duration`, `audio`, `templateJson` et `targetAction` (`capture`, `render` ou `insert`). Le rendu reçoit `sessionId`, `outputTitle` et `templateJson`; l’insertion reçoit `renderId`, le titre exact de la copie, `insertAt` (`end` ou `manual`) et `insertTime`. Les champs et formats sont validés par le registre partagé; aucune option de shell arbitraire n’est admise.

## Comparaison A/B dans le brouillon CapCut lié

Le module natif Comparaison prépare et exporte son manifeste JSON. Pour écrire, il exige ensuite un brouillon lié portant exactement le titre du projet Desktop, CapCut fermé et des sources vidéo/audio déjà référencées dans ce brouillon; cette insertion n’importe aucun média externe. Les pistes A/B, textes et audio de comparaison sont ajoutés après la durée courante, les pistes existantes et les matériaux vidéo sont comparés avant/après, et les timelines ainsi que les métadonnées modifiées sont sauvegardées par la transaction CapCut commune.

Depuis le terminal des agents, précontrôler le manifeste exporté depuis l’interface Desktop, puis demander l’action allowlistée qui nécessite la confirmation Desktop :

```powershell
pnpm run capcut:comparison -- plan capcut.comparison-append-preflight --input projectId=00000008 --input draftId=ID_DU_BROUILLON --input 'projectTitle=Titre exact' --input 'requestPath=C:\Users\kevin\AppData\Local\TrackContent\Desktop\artifacts\comparison\CLE_PROJET\comparison-UUID\manifest.json' --input 'trackTitle=COMPARAISON'
pnpm run capcut:comparison -- run capcut.comparison-append-preflight --project-id 00000008 --input projectId=00000008 --input draftId=ID_DU_BROUILLON --input 'projectTitle=Titre exact' --input 'requestPath=C:\Users\kevin\AppData\Local\TrackContent\Desktop\artifacts\comparison\CLE_PROJET\comparison-UUID\manifest.json' --input 'trackTitle=COMPARAISON'
pnpm run capcut:comparison -- plan capcut.comparison-append --input projectId=00000008 --input draftId=ID_DU_BROUILLON --input 'projectTitle=Titre exact' --input 'requestPath=C:\Users\kevin\AppData\Local\TrackContent\Desktop\artifacts\comparison\CLE_PROJET\comparison-UUID\manifest.json' --input 'trackTitle=COMPARAISON'
```

Le précontrôle refuse les chemins de manifeste hors du dossier d’artefacts du `projectId`, les sources absentes du brouillon, les miroirs divergents, un canevas qui n’est pas déjà vertical 9:16 et toute divergence `projectId`/`draftId`/titre. Après le plan d’insertion, exécuter `pnpm run capcut:comparison -- run capcut.comparison-append --project-id 00000008 --input ...` depuis l’orchestrateur d’agents Desktop; son approbation et le verrou partagé `capcut-write` restent obligatoires.

Les captures, rendus MP4 et rapports sont placés sous `%LOCALAPPDATA%\TrackContent\Desktop`, inscrits comme artefacts avec empreinte SHA-256 et consultables dans la GUI. Le précontrôle d’insertion mesure le brouillon source et les MP4 à copier puis compare l’espace requis au volume CapCut. Capture, rendu et insertion demandent une confirmation récente dans Desktop. L’insertion exige CapCut fermé, crée une copie du brouillon lié et vérifie que la source reste intacte et que ses miroirs sont cohérents. Les contrôles automatisés du contrat et des paramètres ne remplacent pas encore un essai sur copie réelle, le contrôle de reprise après redémarrage ni l’installateur final.

## Habillage B-roll Express dans Track Content Desktop

Dans le Studio de montage natif, l’action **B-roll** de la barre de timeline et **Habiller en B-roll** du panneau Médias ouvrent le même préparateur. Il réunit les vidéos MP4 H.264 ou WebM VP9 déjà présentes dans la Composition, le hub média `01_sources/b-roll` et les fichiers choisis dans la fenêtre. L’analyse garde les sources valides, examine les changements de scène et signale les fichiers écartés.

Choisis le rythme **Voix off / pauses**, **Cadence dynamique** ou **Remplir la sélection**, puis une piste déverrouillée, le cadrage et le comportement en cas de sources courtes. L’aperçu montre la couverture et l’ordre des plans avant l’application. Les fichiers externes retenus sont copiés dans le hub B-roll du projet; clips, cadrage et audio source muet sont appliqués dans une transaction annulable avec Ctrl+Z.

Le registre Agent-First expose `studio.broll-assemble` via `tools/studio-broll-assemble.mjs`. Sa commande native IPC exige le projet et la Composition déjà ouverts dans le Studio, utilise les mêmes règles de planification et renvoie un reçu avec les timecodes, la couverture et l’état undo. Les écritures dans la Composition restent donc rattachées au contexte actif.

## Texte dynamique dans Track Content Desktop

Le module **Texte dynamique** garde son brouillon et ses six templates dans SQLite par projet. Le rendu HyperFrames est exposé par `video.dynamic-text-preflight` et `video.dynamic-text-render` dans le registre allowlisté; l’interface native crée elle-même le JSON v1 dans `%USERPROFILE%\.track-content\TrackContent\Desktop\agent-inputs`, ce qui lie la demande au projet actif. Le précontrôle vérifie les champs, le runtime HyperFrames, FFmpeg et l’espace de destination sans lancer Chromium ni écrire de fichier résultat.

Dans Desktop, choisir **Précontrôler le rendu**, puis **Préparer le rendu** après un précontrôle positif. L’aperçu encode en 540 × 960; le rendu final en 1080 × 1920, tous deux à 30 i/s. Le rendu exige la confirmation dans Desktop et prend le bail partagé `heavy-render` (estimation de 4 096 Mio, 3 threads); HyperFrames reprend le bail parent au lieu d’en réserver un second. Il vérifie de nouveau les entrées et l’espace au démarrage, puis le module vérifie la taille et l’empreinte SHA-256 avant d’inscrire atomiquement l’opération et le MP4 dans la bibliothèque du projet. Les estimations de disque et de ressources ne sont pas des mesures de pics.

Le workspace natif **Motion HyperFrames · templates vidéo** lit son catalogue de 123 templates depuis `native/track-content-desktop/resources/motion-template-catalog.v1.json`, généré depuis `app/domain/motion-template-catalog.ts` par `pnpm run desktop:sync-motion-catalog`. Il sépare les templates classiques des chaînes multi-outils et affiche leurs paramètres d’automatisation et les étapes de pipeline. Le storyboard permet d’ajouter, retirer et réordonner les images en mode « Images fournies », d’enregistrer une copie vérifiée des médias, de copier ou enregistrer les recettes et manifestes, et de rendre une prévisualisation MP4 540p ou le rendu final 1080p. Les brouillons, emplacements, légendes, fichiers image/audio/vidéo et manifestes restent liés au `projectId` actif. Les scripts allowlistés `video.motion-template-preflight` et `video.motion-template-render` vérifient le catalogue, les empreintes des médias, HyperFrames/FFmpeg/Chrome Headless Shell, la destination et l’espace disque; le rendu 540p/1080p passe par le scheduler partagé et réclame une confirmation Desktop. Le serveur média de boucle locale n’est démarré que pendant le précontrôle/rendu. Le runner WebM HyperFrames des 53 animations historiques est distinct du rendu MP4 des templates.

### Export WebM des 53 animations Motion dans Track Content Desktop

Les commandes allowlistées `video.motion-sequence-preflight` et `video.motion-sequence-render` réutilisent le moteur Canvas de l’ancien Motion Studio. Le manifeste versionné `track-content-motion-sequence-render-v1` porte le `projectId`, la révision et le snapshot natif; il ne permet pas de transmettre de code ou de chemins de médias arbitraires. Le runner valide le catalogue des 53 animations, les options et la somme SHA-256 de chaque média référencé. Il reprend les règles de l’export Web actuel : choix unique ou montage ordonné, durées de scène bornées entre 1,5 et 8 secondes, format 16:9/1:1/9:16 à 30 i/s, réglages visuels globaux issus de la scène sélectionnée, et son de cette scène. La vidéo réelle ne sert que pour `house-5s-pro` dans la vue éditeur; les images seules ne sont pas intégrées à cet export historique.

Le précontrôle ne rend rien. Il contrôle les versions locales de Node, HyperFrames, FFmpeg, FFprobe et Chromium headless, vérifie la présence des encodeurs WebM, décode un court échantillon audio/vidéo, calcule exactement les images (`durée × 30`) et vérifie la destination ainsi qu’une réserve disque estimée. Le rendu exige la confirmation Desktop et le bail partagé `heavy-render` (estimation de 4 096 Mio, 3 threads); le runner vérifie le bail hérité, reprend les gardes avant rendu et valide codec, dimensions, cadence, durée, nombre d’images et canal alpha avec FFprobe, puis décode entièrement la sortie avec FFmpeg avant de remettre un reçu contenant ces mesures, SHA-256 et chemin final. Il exige le Chromium Headless Shell déjà livré et ne déclenche jamais son téléchargement. Le texte est peint dans un canvas; le contrôle de contraste DOM de HyperFrames est donc désactivé pour cette composition, sans prétendre auditer le contraste du texte du canvas. Aucune navigation utilisateur n’est pilotée.

Depuis le terminal de développement, on peut afficher les contrats et préparer le précontrôle de la demande créée par Desktop :

```powershell
pnpm run agent:scripts -- show video.motion-sequence-preflight
pnpm run agent:scripts -- plan video.motion-sequence-preflight --project-id project-1 --input "requestPath=$env:USERPROFILE\.track-content\TrackContent\Desktop\agent-inputs\motion-sequence.json"
```

Le préflight renvoie `request_sha256` sur les octets exacts du JSON et `snapshot_sha256` sur `JSON.stringify(snapshot)`. Desktop doit transmettre le premier à l’action render sous `preflightRequestSha256`; le runner le compare avant de demander le bail, puis relit et revérifie le fichier une fois le bail acquis. Le reçu de rendu renvoie les deux valeurs pour permettre à la GUI de prouver qu’elle sauvegarde exactement le snapshot approuvé.

Le rendu est déclenché dans Track Content Desktop pour conserver sa confirmation et lier ensuite le reçu à Opérations et résultats. Le runner inscrit les PID Chromium/FFmpeg et les outils de validation au bail partagé; l’action active `gracefulCancellation`, qui transmet le marqueur d’annulation du gestionnaire et arrête HyperFrames avant de supprimer la sortie partielle. Les tests de contrat ne remplacent pas encore le smoke WebM + annulation dans l’installateur ni le contrôle visuel des 53 séquences.

Le précontrôle sans rendu peut aussi être demandé depuis le terminal avec un JSON v1 présent dans `agent-inputs` :

```powershell
pnpm run video:dynamic-text-preflight -- --input "requestPath=$env:USERPROFILE\.track-content\TrackContent\Desktop\agent-inputs\dynamic-text.json"
```

Le rendu est lancé depuis Track Content Desktop afin que la confirmation humaine soit enregistrée dans l’application. Chromium est utilisé uniquement en headless par HyperFrames comme moteur de rendu, jamais comme interface ni pour piloter un site.

## Créer et rendre un Quiz dans le Studio de montage

Depuis le 18 novembre 2026, le module autonome **Quiz vidéo** n’existe plus : son écran Desktop, sa page web `/tools?tool=quiz-video`, ses commandes CLI `quiz-video validate|export`, ses scripts `quiz-video.preflight` et `quiz-video.render`, le runner `tools/quiz-video-desktop-render-runner.mjs` et les scripts npm `video:quiz-preflight` / `video:quiz-render` ont été retirés.

Le quiz se conçoit maintenant uniquement dans le **Studio de montage**. Le panneau gauche **Quiz** expose le gabarit groupé `quiz-scanner-dynamic` du manifeste `TemplateManifest` (catégorie `quiz`) ; le déposer crée un `QuizClip` dont le contenu est un `crate::quiz_video::Draft`, et l’Inspecteur édite le pays, le template, la question, les trois réponses, la bonne réponse, l’explication, le CTA et la durée, bornée de 5 à 15 secondes. Le rendu suit le montage lui-même — export de la timeline puis version ajoutée à **Bibliothèque → Rendus** — et non une action dédiée à un module quiz.

Dans une composition du Studio, le markup et le timing HyperFrames du quiz viennent de `tools/studio-hyperframes-scene.mjs` (`quizVideoTiming`, `quizMarkup` et ses styles `.qvh-*` embarqués dans la scène) ; le moteur de rendu natif reste `native/track-content-desktop/src/editing_studio/composition-renderer.js`.

## Extraire le style d’une vidéo de référence pour un gabarit motion

```powershell
node tools/motion-style-extractor.mjs <url-ou-chemin-mp4> [--out <dossier>] [--max-seconds 30]
# ou, depuis package.json
pnpm run motion:style-extractor -- "https://exemple.tld/ref.mp4" --out output/tmp/motion-style
```

L’outil accepte une URL `http`/`https` (téléchargement `fetch` avec User-Agent standard, limite 180 s) ou un chemin local, et borne toujours l’analyse à 30 secondes, quelle que soit la durée de la source. Il sonde la vidéo avec `ffprobe`, détecte les changements de plan (`select='gt(scene,0.28)'`), prélève jusqu’à six images clés — les plans détectés d’abord, un pas régulier ensuite — et échantillonne la palette en RGB brut via un `scale=16x16` interne, sans dépendance npm.

Deux fichiers sortent du dossier `--out` :

* `style-blueprint.json` : canevas mesuré, durée, i/s, horodatages des plans, palette (fond, surface, accents, texte lisible), images clés et recettes motion suggérées parmi les treize primitives procédurales.
* `template-draft.v1.json` : squelette `TemplateManifest` de catégorie `motion`, déjà conforme à `native/track-content-desktop/resources/editing-studio/template-manifest.v1.schema.json` (`V_Fond` en première piste, paramètres `titre`, `indicateur`, `couleurAccent`), à affiner avant application.

Le script est enregistré comme `video.motion-style-extractor` dans `tools/agent-script-registry.mjs` (`risk: "write"`, profil `light`, 384 Mio, une file d’exécution) et s’exécute sous le bail de l’ordonnanceur partagé `tools/resource-scheduler.mjs`, que la commande vienne du terminal ou d’un agent. Une planche de contact optionnelle accompagne les images clés quand le filtre `tile` de FFmpeg est disponible. L’étape suivante est éditoriale : l’agent ajuste le brouillon, puis le pose avec `editing-studio template apply` (scène complète ou `component_track` pour une brique seule).

## Industrialiser templates, pêle-mêles WebP et pool Multi-CDN

Trois utilitaires complètent l'extracteur pour passer à l'échelle (des milliers de templates stockés hors Git dans `templates-hub/`) :

* `node tools/template-factory.mjs <url-ou-chemin-mp4> --mode reference_only [--slug <reference-id>] [--sync-cdn online|local_only]` (`pnpm run motion:reference-ingest`, registre `video.reference-ingest`) : ingère provenance, palette HD, beats et planches paginées sans créer de manifeste ni de skill générique. Le mode `scaffold` reste le défaut de `video.template-factory`; il écrit des durées microsecondes dès 0,5 s et des ancrages `from_start` pour les entrées. Les tags `--narrative-role`, `--motion-energy` et `--media-mode` utilisent le vocabulaire figé de `tools/template-taxonomy.mjs`.
* `node tools/template-board-generator.mjs <chemin-video.mp4> [--rows 3|4]` (`pnpm run motion:template-board`, registre `video.template-board-generate`) : extrait une grille WebP 4×4 légère, shardée par SHA-256 dans `templates-hub/boards/`. L'API `generateBoardSet` répartit jusqu'à 64 vignettes sur quatre planches.
* `node tools/cdn-storage-pool.mjs status|upload|sync` (`pnpm run motion:cdn-pool`, registre `video.cdn-pool-sync`) : suit les quotas dans `templates-hub/cdn-quota-ledger.json`, vérifie le SHA-256 distant, normalise ImageKit avec `tr=orig-true` et synchronise ImageKit, Publitio et Cloudinary en mode local-first. `HF_TOKEN` et `HF_TEMPLATES_DATASET_REPO` activent la sauvegarde froide optionnelle via `--cold-backup`; `sync` l'active aussi. Toutes les écritures du hub utilisent le verrou partagé `templates-hub-write`.

Après la fabrication, lancer explicitement `editing-studio template index` pour rendre le manifeste consultable dans le catalogue FTS5. La fiche de provenance est conservée dans `templates-hub/references/<id>.v<version>.json`; elle déduplique les références identiques par SHA-256 du fichier source et conserve les changements comme nouvelles versions. Les champs auteur, plateforme, page et publication sont facultatifs; le statut des droits reste `unverified` par défaut. La planche stockée en ligne et la vidéo source analysée sont deux ressources distinctes.

Un montage réutilisable vit dans `templates-hub/playbooks/`. Déclarer le titre, les formats, la durée totale et les scènes ordonnées avec leur identifiant, leur version, leur durée et leur intention. La liste et la recherche de templates proposent le montage en une entrée. Les scènes restent accessibles dans **Briques** et par leur identifiant CLI. `editing-studio template show fable-5-2-reel-playbook` donne les sections, leurs repères et les champs nommés par scène. `editing-studio template apply` insère ce montage en une instance repliable de 28 s, avec les clips et images clés natifs.

## Convertir les légendes Pro depuis Track Content Desktop

Dans le **Studio de montage → tiroir CAPCUT**, le précontrôle en lecture seule détecte les légendes Pro et expose leur texte et leurs timecodes. L’import ajoute des `TextClip` éditables sur une piste dédiée et s’annule avec `Ctrl+Z`. Les commandes allowlistées `capcut.caption-conversion-preflight` et `capcut.caption-conversion-apply` conservent l’audit du schéma, des miroirs et de l’empreinte, le contrôle CapCut ouvert/fermé, l’idempotence, la sauvegarde vérifiée sous `%LOCALAPPDATA%\\TrackContent\\Desktop\\backups\\capcut` et l’approbation Desktop avant l’écriture. La conversion exige le `draftId` lié au `projectId` actif et des titres Studio/CapCut identiques.

Pour examiner un brouillon explicitement lié depuis le terminal :

```powershell
pnpm run capcut:caption-preflight -- --draft-id <draftId>
```

Pour convertir, lancer le précontrôle depuis le panneau **CAPCUT**, puis cocher la confirmation et approuver l’écriture dans Desktop. La commande d’écriture n’est pas publiée comme raccourci de terminal afin que la décision reste enregistrée dans Desktop.

## Prévisualiser et appliquer une opération de timeline CapCut

Ces raccourcis passent par le gestionnaire et son ordonnanceur. Indiquer le projet CapCut explicitement; commencer par l’inspection et les prévisualisations, qui n’écrivent rien :

```powershell
pnpm run capcut:inspect -- --project-id 00000007 --input "projectPath=C:\\...\\draft_content.json"
pnpm run capcut:split -- --project-id 00000007 --input "projectPath=C:\\...\\draft_content.json" --input cutPositions=3.2,6.5 --input trackIndex=0
```

`capcut:split` est une simulation. L’ancien `capcut:split-apply` reste désactivé car il accepte un chemin arbitraire sans vérifier la liaison canonique. Pour une réparation bornée et liée au registre, écrire un manifeste dans `project/<id>/production/`, puis utiliser `capcut.cut-repair-preflight` et `capcut.cut-repair-apply` via le gestionnaire. Cette voie vérifie `projectId`, `draftId`, titre, version CapCut, empreinte des miroirs, CapCut fermé et sauvegarde complète avant écriture; les opérations admises sont explicitement limitées par l’adaptateur. L’adaptateur 9.5 décrit ici n’autorise que l’inspection et les réparations de coupes par manifeste, pas les commandes génériques de split/retrait.

Pour simuler le retrait de plages et vérifier que le brouillon ne contient pas de pistes audio, texte ou effet susceptibles de se désynchroniser :

```powershell
pnpm run capcut:remove -- --project-id 00000007 --input "projectPath=C:\\...\\draft_content.json" --input "segments=00:00:02.000-00:00:04.000"
```

`capcut:remove` est en lecture seule. Pour appliquer le retrait, utiliser `capcut:remove-apply` avec les mêmes entrées; cette tâche exige CapCut fermé, relance les contrôles, refuse les pistes non vidéo et crée une sauvegarde avant d’écrire. Le chemin cible doit toujours provenir du projet CapCut explicitement sélectionné.

## Classer un projet par son type de contenu

Le type de contenu (`Tutoriel`, `Transformation avant / après`, …) est une **vue** du registre, pas un rang de dossier : les dossiers-projets restent des identifiants numériques à la racine de `project/`. L’autorité est le champ `Type de contenu` du projet Studio; `Info.md` et `project/Index.md` (colonne « Type de contenu » et section « Répertoire par type ») n’en sont que des reflets.

```powershell
pnpm run project:type-reconcile -- preview --folder 00000003
pnpm run project:type-reconcile -- apply --folder 00000003 --type "Transformation avant / après" --from "Type de contenu" --subject-to "Sujet confirmé"
pnpm run project:dossiers -- index
pnpm run project:dossiers -- audit
```

`index` régénère `project/Index.md` (colonnes, « Répertoire par type », mesures, compteurs) à partir des `Info.md` et de l’inventaire local : ces zones ne se tiennent jamais à la main. Depuis le 27 septembre 2026, l’audit refuse une vue restée obsolète après un changement de type, ce qui rend l’étape `index` obligatoire avant `audit`.

`--from` indique le libellé réellement présent dans `Info.md` quand il diffère du libellé canonique (`Type confirmé`, `Type de contenu / sujet`, …); `--subject-to` reçoit la description libre existante, qui n’est jamais supprimée. Le type doit être canonique ou déjà être la valeur confirmée du projet Studio (un type personnalisé se déclare d’abord dans l’interface Studio, Bibliothèque · Types, qui le stocke dans le navigateur). L’audit refuse désormais un `Info.md` dont le type diffère de celui de Studio.

Le workflow actuel vise les clips 1080 × 1920 à 30 i/s. Les scènes visuelles et les outils employés pour les produire restent adaptables au sujet; cette chaîne n’impose pas de générer toute la vidéo avec un modèle.

## Produire la formation Codex sans recalculer chaque scène

`pnpm run video:codex-training` produit les huit scènes et leur narration locale. HyperFrames rend une seule composition de 60 secondes; FFmpeg fabrique l’aperçu 1080 × 1920 puis extrait chaque plage horodatée de ce rendu pour produire les clips verticaux. Cela évite de recalculer chaque scène séparément. Chaque MP4 et sa durée restent contrôlés avant l’écriture du manifeste CapCut. Les intermédiaires de scènes séparés ne sont pas régénérés.

## Politique de moteur vocal (règle dans [`../../memory/agents/03-video-capcut-medias.md`](../../memory/agents/03-video-capcut-medias.md))

La politique vocale a une seule autorité : [`../../memory/agents/03-video-capcut-medias.md`](../../memory/agents/03-video-capcut-medias.md) (« Voix de synthèse ») (Edge TTS par défaut, une seule relance avant le premier octet audio, revue partagée `pending` → `approved` + `continue_allowed`, Kokoro sur demande explicite). Ce qui suit ne documente que le **lancement** : `voice:polish` nettoie un audio existant et ne génère pas de voix; `voice:kokoro-fr` génère via `.venv-kokoro` et exige un motif d’autorisation.

## Poser une voix off française générée localement (Kokoro — demande explicite requise)

`voice:polish` (**`tools/voice-polish.mjs`**) ne génère **pas** de voix : il nettoie un audio déjà existant (bruit, clics, dynamique, niveau) avec FFmpeg. La génération locale facultative Kokoro appartient à `tools/generate-kokoro-fr.py`, exécuté par le venv `.venv-kokoro` (`kokoro-onnx` 0.6.1 + poids `models/kokoro/kokoro-v1.0.onnx` et `voices-v1.0.bin`), déclaré comme option agent `audio.kokoro-fr`; la politique d’autorisation ci-dessus s’applique à chaque lancement.

Le nettoyage est aussi disponible comme entrée agent `audio.voice-polish`. La source reste intacte; choisir un nouveau chemin de sortie. Sans `--force`, le script refuse d’écraser un fichier existant.

Les paramètres `Origine`, `Cadence`, `Traitement de la ronflette` et `Réparer le clipping` apparaissent sous forme de listes de choix dans le gestionnaire de scripts; les valeurs sont aussi contrôlées dans le registre. Le CLI refuse une sortie déjà présente par défaut; seul `--force` autorise son remplacement. `--declip on` active la réparation, tandis que `--declip off` la désactive.

```powershell
$productionDir = "project/<projectId>/production" # Remplacer <projectId> par l’identifiant du projet courant.
pnpm run voice:polish -- --input "$productionDir/voix-source.wav" --output "$productionDir/voix-propre.wav" --voice-source generated --voice-pace normal --report "$productionDir/voix-propre.json"
```

```powershell
pnpm run voice:kokoro-fr -- --project-id 00000006 `
  --input inputText=project\00000006\production\narration.txt `
  --input outputWav=project\00000006\production\voix-off.wav `
  --input authorization=demande-explicite `
  --input voice=ff_siwis --input speed=1.15 --input pause=0.12
```

Cette commande passe par le gestionnaire de scripts : le texte et la voix sont exécutés avec le même bail RAM/CPU partagé que les autres tâches. Pour appeler le fichier Python directement, il faut fournir un bail valide; le chemin pris en charge est `pnpm run voice:kokoro-fr`. Le gestionnaire et le script exigent une source d’autorisation (`demande-explicite` ou `permission-explicite`); ce champ évite l’oubli, et l’agent doit vérifier dans la conversation que la demande ou l’autorisation existe réellement.

Contrôles et pièges vérifiés le 2026-09-27 sur le dossier `00000006` :

- **Calibrer la cadence avant toute narration complète.** La vitesse par défaut du script (0,95) produit un débit plus lent que celui d’une piste de légendes existante. Mesurer d’abord le débit imposé par le brouillon : `caractères ÷ somme des durées des segments de textes`. Sur `0927`, il fallait 20,4 car/s alors que Kokoro à 1,0 sort 17,5 car/s. Le couple `--speed 1.15 --pause 0.12` a ramené deux fenêtres testées à +2,4 % et −0,4 % de leur cible. Sans ce calibrage, une narration de 19 minutes dérive de plusieurs minutes et ne correspond plus aux sous-titres.
- **Le texte d’une légende automatique n’est pas un script.** Les segments de `recognize_text` coupent les phrases (`368` sur `609` sans ponctuation finale) et cassent l’élision (`n 'a`, `c 'est`) dès qu’un mot traverse une jointure de segment : regrouper par phrase et recoller les élisions **avant** la synthèse, sinon la voix bute sur chaque apostrophe.
- **Vérifier les erreurs de transcription avant de parler.** Le corpus portait des noms propres incohérents (`Anthropx`, `Anthropique`, `Entropique` pour une même entité, `bord en avant` pour `bond en avant`). Une voix off lirait l’erreur à haute voix : la correction du texte doit être décidée puis propagée aux segments de sous-titres, sinon l’audio et l’écran divergent.
- Avant une narration complète, confirmer le texte et les voix du projet. La voix unique conserve son contrôle natif d’essai et d’approbation; le duo écrit un reçu `pending` que l’utilisateur écoute intégralement dans le Studio avant validation et insertion explicites. Ne jamais réutiliser un rendu rejeté.
- Edge TTS passe par le service en ligne de Microsoft, dépend du réseau et peut ne pas fournir de timecodes mot à mot complets. La voix par défaut et les règles d’usage sont dans [`../../memory/agents/03-video-capcut-medias.md`](../../memory/agents/03-video-capcut-medias.md) (§ « Voix de synthèse »); la valeur technique est portée par `TTS_DEFAULT_VOICE_KEY` dans `tools/tts-voice-catalog.mjs`.

## Générer une narration Edge TTS dans Montage vidéo

La génération native est disponible dans **Montage vidéo**. Le runner et l’interface acceptent une demande individuelle v1 ainsi qu’un lot v2 de quatre auditions de profils; `audio.tts-preflight` et `audio.tts-generate` déclarent les deux formats. La narration complète reste une demande individuelle après écoute et validation de l’audition choisie. Vérifier le schéma et les capacités du build réellement actif avant d’utiliser ce parcours.

Une audition ou narration à profil unique reste compatible avec le schéma v1 `native/track-content-desktop/schemas/voice-tts-request.v1.schema.json`, sous `%LOCALAPPDATA%/TrackContent/Desktop/agent-inputs/`. L’utilisateur ouvre et écoute le MP3 d’audition, puis valide explicitement la voix avant toute narration complète. Cette validation est liée au projet, à la voix, à la langue, au profil et aux réglages; changer un de ces paramètres exige une nouvelle audition. La demande v1 contient `project_id`, `purpose` (`audition` ou `narration`), le texte (20 000 caractères maximum pour la narration), `language` (`auto`, `fr`, `en`, `es`, `it`, `de`, `pt`), `voice` (`male`, `female`, `henri`), `profile` (`natural`, `warm`, `clear`, `dynamic`) et les six valeurs `settings`.

Le précontrôle exige `edge-tts` **7.3.0 ou plus**, version qui prend en charge le handshake Microsoft actuel; il demande ensuite le catalogue Edge TTS (sans transmettre le texte), puis vérifie FFmpeg, le bail `speech-inference` avec le verrou `voice-tts`, le projet natif et l’espace disque. Une version antérieure est refusée avant synthèse et le runner ne met jamais le paquet à jour automatiquement. La génération individuelle passe par `edge-tts-word-sync.py` (une nouvelle tentative maximum, uniquement si la connexion échoue avant le premier octet audio), valide le MP3 et exige un repère temporel par mot. Edge TTS reste le moteur par défaut; un échec réseau est affiché et ne déclenche aucun repli Kokoro. MP3, SRT et rapport sont enregistrés dans `Desktop/artifacts/voice/<empreinte-projet>/tts-<request_id>/` et leurs empreintes sont inscrites avec les opérations Desktop. `voice:tts` ne fait qu’afficher le plan depuis la CLI; avec `--input requestPath=... --input requestSha256=...`, il montre le plan lié à l’empreinte exacte. `audio.tts-generate` exige une confirmation Desktop à usage unique pour chaque demande individuelle.

Depuis le CLI natif, le précontrôle en lecture seule peut être lancé après avoir préparé une demande de script. Cette commande ne génère pas d’audio :

```powershell
$requestPath = "$env:LOCALAPPDATA\TrackContent\Desktop\agent-inputs\voice-tts.json"
$requestSha256 = (Get-FileHash -LiteralPath $requestPath -Algorithm SHA256).Hash.ToLowerInvariant()
pnpm run voice:tts -- --input requestPath="$requestPath" --input requestSha256="$requestSha256"
$json = @{
  schema_version = 1
  script_id = 'audio.tts-preflight'
  project_id = '<projectId>'
  inputs = @{ requestPath = $requestPath; requestSha256 = $requestSha256 }
} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText((Join-Path (Get-Location) 'voice-preflight.json'), $json, [Text.UTF8Encoding]::new($false))
track-content-desktop.exe scripts plan .\voice-preflight.json
track-content-desktop.exe scripts run .\voice-preflight.json
```

Dans **Montage vidéo**, Desktop prépare la demande et son empreinte, demande le précontrôle, puis exige l’audition écoutée et validée avant de confirmer une narration complète. Il enregistre ses sorties dans les résultats du projet natif. Le CLI refuse les actions qui rendent ou écrivent des médias.

## Générer et réviser une narration dans le Studio de montage

Le parcours vocal utilisateur se trouve dans **Studio de montage → Montage vidéo → Audio → Voix**. La génération Edge TTS à voix unique reste gérée par `audio.tts-preflight` et `audio.tts-generate`; elle ne passe pas par le lecteur d’auditions web.

Pour une narration à deux voix, ouvrir **Audio → Voix → Duo**, choisir le manifeste du projet sous `project/<folderId>/production/`, puis lancer la génération. Le manifeste lie le `projectId`, le dossier canonique, le script source et deux rôles voix/profil. Le gestionnaire lance `audio.voice-narration-duo`; le script vérifie la session locale et le texte avant la synthèse, puis écrit le MP3 dans `medias/<folderId>/02_generations/voix/`. Le rapport, le SRT par réplique et `studio-result.json` restent sous `project/<folderId>/production/audio/<dossier>/<requestId>/`; le reçu indique `audio.storage: "media-hub"` et le nom de fichier.

Le Studio découvre et vérifie ce reçu dans **Audio → Sources → Rendus à écouter et valider** : projet, empreintes du script et du MP3, texte, rapport et sous-titres. La validation n’est activée qu’après l’écoute complète. Elle reste liée à la composition et au hash exact du MP3. **Insérer dans la timeline** est une action distincte qui revalide ces liens et exige une piste Voix déverrouillée. Une génération ne modifie donc pas la composition automatiquement. Si les repères mot à mot sont partiels, le SRT par réplique reste consultable et l’interface affiche cette limite.

Les anciens contrats `audio.voice-audition`, `audio.voice-review-status`, `audio.voice-narration` et `audio.voice-narration-review-status` sont désactivés. Ils ne publient plus de médias sous `public/production/`, ne créent pas d’artefacts de revue `/tools` et ne doivent pas être utilisés pour écouter ou approuver une narration. L’API locale de session ne sert qu’au contrôle d’accès du service TTS; la revue et les décisions appartiennent au Studio.

## Incruster des illustrations animées par-dessus une vidéo (overlay)

Pour illustrer en direct les propos d'une vidéo déjà montée (vidéo source jamais masquée), la chaîne overlay est réutilisable pour tout projet :

1. Extraire la narration horodatée du brouillon (textes + timings de la piste texte) et définir les scènes dans `project/<id>/production/overlay-manifest.json` (positions absolues en secondes, palettes, beats). Voir `project/00000005/production/overlay-manifest.json` comme exemple.
2. Rendre les scènes (fond transparent, ProRes 4444 alpha) :

   ```powershell
   pnpm run video:overlay-render -- --project 00000005 [--scene 2] [--preview]
   ```

   Le script rend chaque scène via la composition HyperFrames pilotée par props dans `app/domain/overlay-illustrations-hyperframes/`, vérifie chaque MOV avec `ffprobe`, puis écrit `production/overlay-render-report.json` et `production/capcut-overlay-manifest.json`.

3. Fermer CapCut puis incruster à positions absolues :

   ```powershell
   pnpm run capcut:overlay-insert -- --project-id 00000005 --input manifestPath=project/00000005/production/capcut-overlay-manifest.json
   ```

   Le script ajoute UNE nouvelle piste vidéo (segments placés à `startSeconds`, jamais concaténés), copie les médias dans le dossier interne du brouillon, contrôle les 4 miroirs de timeline, préserve strictement les pistes existantes et restaure les snapshots en cas d'échec.

4. Produire l'aperçu composé pour relecture humaine depuis l'interface :

   ```powershell
   pnpm run video:overlay-preview -- --project 00000005
   ```

   L’aperçu superpose les MOV alpha sur la vidéo source du brouillon dans une seule commande FFmpeg et une seule passe d’encodage; chaque scène est décalée selon son horodatage du manifeste, tandis que les intervalles sans overlay laissent apparaître la vidéo source. Le résultat est écrit dans `public/demos/<id>-overlay-preview.mp4`. Aucune écriture dans CapCut. `--limit 15` plafonne la durée totale à 15 secondes; `--out work/mon-aperçu.mp4` permet de choisir un fichier de sortie, qui est remplacé s’il existe déjà. La cadence constante du manifeste est imposée au MP4 final.

Les scènes sont des composants génériques pilotés par le manifeste : `counter` (compteur 0 → cible), `badge` (anneau de progression), `stairs` (escalier d'étapes), `status-card` (carte + pastille de statut), `compare-bars` (N barres comparatives nommées, idéal pour une réaction documentée : scores, prix, durées) et `stat-big` (un seul chiffre mis en avant : pourcentage, durée, année, quantité). Changer les textes, couleurs, durées et positions dans le manifeste suffit pour un autre projet. Positions disponibles : `bottom-left`, `bottom-right`, `bottom`, `center`, et le tiers supérieur `top`, `top-left`, `top-right` — à privilégier quand la piste de sous-titres du brouillon est centrée en bas, pour ne jamais la couvrir.

- `compare-bars` reçoit `elements` : `title`, `unit`, `decimals`, `bars: [{ label, value }]`, `maxValue` (facultatif), `delta` (badge, facultatif) et `lowerIsBetter` (true quand la plus petite valeur est la victoire — prix, durée — pour mettre en avant la bonne barre au lieu du maximum). Chaque scène doit déclarer explicitement `kind` et `elements` dans le manifeste : les replis `mapKind`/`defaultElements` du script de rendu ne couvrent que l'ancien projet `00000005`.
- `stat-big` reçoit `elements` : `kicker` (sur-titre), `value` (nombre), `prefix` (ex. `-` pour une baisse), `unit` (ex. ` HEURES`, ` %`), `decimals`, `suffix` (facultatif) et `caption` (ligne secondaire). Le chiffre s'anime de 0 vers `value` puis soulignement accent.

**Blocage connu — piste de fond de base** : `capcut-overlay-insert` exige qu'UNE piste vidéo existe déjà dans le brouillon (`source.tracks.some(type === "video")`) et place toujours la nouvelle piste par-dessus (`render_index + 1`, `has_alpha: true`). Un brouillon sans aucun média (que des textes, comme `0927`) refuse donc l'insertion, et les cartes flotteraient sur la transparence. Il faut d'abord créer une piste de fond opaque en position de base (`render_index` minimal, `has_alpha: false`) — ce qu'aucun outil actuel ne fait. À outiller avant toute insertion réelle dans CapCut.

Leçons de la première production (à réutiliser) :

- Le rendu overlay HyperFrames doit conserver l’alpha ProRes 4444; vérifier le pix_fmt réel avec ffprobe (`yuva*` attendu).
- Un MOV alpha est validé en extrayant son canal alpha (`ffmpeg -vf alphaextract`) : le contenu doit y apparaître, sinon l'incrustation serait invisible ou inversée.
- Composer l'aperçu par segments fenêtres puis concat par le FILTRE `concat` (pas le demuxer) : les étiquettes de flux doivent être `[i:v][i:a]` avec l'index réel d'entrée, sinon le filtre échoue silencieusement sur certains builds.
- `video:overlay-render` utilise d’abord le chemin FFmpeg fourni par Desktop (`TRACK_CONTENT_DESKTOP_FFMPEG_PATH`), puis `FFMPEG_BIN`, le binaire local `ffmpeg-static` et enfin FFmpeg dans le `PATH`. Pour les aperçus, il interroge les encodeurs disponibles et choisit `libx264`, `libopenh264`, `h264_mf` ou `mpeg4` avec les options adaptées. Si aucun MP4 ne peut être encodé, il produit une image PNG de repli; si cela échoue aussi, il consigne l’avertissement dans le rapport et continue — les MOV ProRes, le `overlay-render-report.json` et le `capcut-overlay-manifest.json` restent écrits.

## Rendre les outils plus rapides pour les prochains agents

- Appeler les scripts répertoriés au lieu de reconstruire les mêmes étapes à la main.
- Garder les scripts génériques pilotés par manifeste. Les identifiants et décisions créatives propres au projet restent dans son dossier.
- Pour ajouter une étape commune, l’ajouter à `package.json`, à `tools/agent-script-registry.mjs` et à ce guide.
- Avant plusieurs tâches simultanées, consulter le budget avec `pnpm run scripts:resources`. L’ordonnanceur partagé estime la RAM et les threads CPU, garde par défaut 8192 Mio libres pour le système et met les rendus en file quand ce plancher ne peut pas être préservé.
- Déclarer `resources: { profile, memoryMiB, cpuThreads, locks }` pour un nouveau rendu du registre. Un script vidéo lancé directement doit prendre un bail dans `tools/resource-scheduler.mjs`, transmettre l’environnement du bail à ses processus enfants et limiter explicitement les threads si l’outil le permet.
- `resourceLeaseEnvironment()` transmet aussi le dossier canonique de l’ordonnanceur. `registerResourceProcess(pid)` inscrit les enfants sur le bail actif ou hérité; un bail absent du disque ou invalide fait échouer cette inscription. `verifyResourceLease(resources)` vérifie le budget et les verrous réellement enregistrés avant le calcul; un JSON d’environnement seul ne prouve pas la réservation.
- Les besoins RAM déclarés sont des estimations d’admission; aucun profil de pic mémoire n’a encore été mesuré sur les productions complètes. Réduire ou augmenter les estimations après profilage comparatif, sans annoncer un pic réel avant mesure.
- Ne jamais écrire directement dans les JSON CapCut avec un script ad hoc; étendre l’exporteur protégé et mettre à jour ses consignes si un cas d’usage réutilisable manque.
- Pour tout contexte navigateur, suivre [07 — navigateur autorisé](../../memory/agents/07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé); préférer les scripts, API et CLI métier.

## HyperFrames dans Track Content Desktop

Le module Desktop expose les commandes allowlistées `hyperframes.preflight` et `hyperframes.render`, avec les entrées fermées `projectId` et `quality` (`preview` ou `final`). Le rendu exige une approbation à usage unique, un bail partagé `heavy-render`, la composition locale et les dépendances embarquées. Il peut être approuvé dans la GUI, ou depuis la conversation avec `pnpm run agent:scripts -- approve-run hyperframes.render --project-id <projectId> --approval-text <autorisation> --input projectId=<projectId> --input quality=preview`; remplace `preview` par `final` si cette qualité est demandée. Cette seconde voie est explicitement autorisée dans l’entrée de registre et inscrit le texte d’approbation avec l’empreinte des paramètres. Le runner ne lance jamais `pnpm dlx`, ne télécharge pas Chrome et ne contacte aucun service cloud.

Les résultats du module utilisent les actions partagées Desktop : lecteur MP4/WebM intégré, lecture/copie des rapports limitée à 4 Mio avec SHA-256 et export par blocs sans écrasement, exécutés en arrière-plan. L’historique du module affiche toutes les opérations du projet actif; une durée sans horodatage mesuré reste inconnue.

La GUI peut copier une requête agent v1 prête à planifier. Les contrats sont [`hyperframes-request.v1.schema.json`](../../native/track-content-desktop/schemas/hyperframes-request.v1.schema.json) et [`hyperframes-response.v1.schema.json`](../../native/track-content-desktop/schemas/hyperframes-response.v1.schema.json); ils conservent la version, le `projectId` et la qualité choisie.

La composition de référence livrée se trouve dans `native/track-content-desktop/resources/hyperframes-lab/`. Son manifeste de distribution requis est [`native/track-content-desktop/resources/runtime-requirements.json`](../../native/track-content-desktop/resources/runtime-requirements.json). L’installateur doit fournir HyperFrames `0.8.41`, Chrome Headless Shell et FFmpeg aux chemins indiqués par ce manifeste; en leur absence, le précontrôle renvoie les blocages sans commencer le rendu.

Le runner n’active le MP4 direct que si un encodeur matériel H.264 passe un encodage réel et si FFmpeg fournit aussi `libx264`, utilisé par l’assemblage MP4 de HyperFrames `0.8.41`. Une build FFmpeg LGPL peut fournir QSV/NVENC/AMF sans `libx264`; dans ce cas, le rendu doit rester en WebM puis être transcodé en MP4 par le runner avec un encodeur H.264 logiciel disponible. Un test matériel réussi seul ne prouve donc pas que l’assemblage MP4 complet fonctionnera.

Pour examiner les entrées déclarées ou préparer un contrôle depuis le gestionnaire d’agents :

```powershell
$projectId = "MY_PROJECT_ID"
pnpm run hyperframes:desktop -- show hyperframes.preflight
pnpm run hyperframes:desktop -- plan hyperframes.preflight --project-id $projectId --input projectId=$projectId --input quality=preview
```

Un plan CLI n’autorise pas le rendu. Une approbation explicite de l’utilisateur est transmise soit par la GUI native, soit par `approve-run` après accord dans la conversation; dans les deux cas, le reçu est lié au projet et aux paramètres. Les reçus MP4, WebM et JSON sont vérifiés puis enregistrés dans Opérations et résultats.

## Paroles et transcription dans Track Content Desktop

WhisperX **3.8.6** est installé comme outil Python isolé par `uv` (Python **3.12.12**, PyTorch **2.8.0+cpu**) pour l’alignement forcé et les horodatages mot à mot. Le CLI `whisperx` démarre et FFmpeg est disponible; cette machine n’expose pas CUDA, donc l’inférence est CPU. L’installation ne télécharge pas les modèles de reconnaissance/alignment; ils seront récupérés au premier usage ou fournis par `--model_dir`. WhisperX complète `whisper.cpp`, déjà embarqué avec Track Content, et ne fait pas partie du paquet Desktop. Installation reproductible : `uv tool install --python 3.12 whisperx`; contrôle : `whisperx --help`.

Le module Desktop expose `speech.sources`, `speech.preview-frame`, `speech.preflight` et `speech.analyze` dans le registre partagé. Le bouton « Voir » d’un segment extrait une seule image au milieu de sa plage depuis la vidéo explicitement choisie dans le brouillon lié; le service revalide le projectId/draftId/titre, le mediaId, le fichier local et le repère, puis le décodage FFmpeg prend un bail partagé de 512 Mio/1 thread avec le verrou `heavy-render`. L’image JPEG revient dans l’interface Desktop et n’écrit ni copie source ni piste CapCut. L’analyse contrôle l’état de whisper.cpp/FFmpeg et l’espace de la bibliothèque utilisateur, puis demande une confirmation Desktop et un bail `heavy-render` + `capcut-write`. Le moteur est le service local existant, démarré temporairement sur une adresse loopback dynamique; il ne lance pas un serveur de développement et ne modifie pas la timeline CapCut.

Le résultat JSON et une copie locale de la source sont conservés sous `%LOCALAPPDATA%\TrackContent\Desktop\artifacts\speech\`. La copie de la source est vérifiée par rapport à l’empreinte fournie par l’analyse avant que l’écran natif charge les segments. Les commandes réutilisables sont référencées dans `package.json`, `tools/agent-script-registry.mjs` et `native/track-content-desktop/src/tool_catalog.rs`; `pnpm run speech:desktop -- show speech.preflight` permet d’inspecter leur contrat.

`speech.separate-copy` utilise le même point d’entrée `speech:desktop` et exige une demande de revue versionnée sous `Desktop/requests/speech/`, son SHA-256 et une approbation fraîche dans la GUI. Sous un bail `capcut-write` (512 Mio, un thread), le runner vérifie le moteur, la source et la liaison exacte, crée une copie CapCut portant le même titre, puis applique trois pistes de séparation. Il contrôle les empreintes des timelines source avant/après et écrit un rapport hashé. La GUI ne remplace la liaison et n’inscrit l’opération/les artefacts dans SQLite qu’après validation de ce reçu. Une revue ou une révision modifiée invalide la demande; le mode de retrait avec décalage reste absent du catalogue Desktop.

## Inspection Audacity dans Track Content Desktop

Le module `audio` expose 13 actions natives : les neuf commandes de santé, inspection, liaison et surveillance, puis `audacity.run-files`, `audacity.run-approve`, `audacity.capcut-preflight` et `audacity.capcut-apply`. Une surveillance active lance au besoin un service loopback persistant, protégé par un jeton aléatoire conservé dans `%LOCALAPPDATA%/TrackContent/Desktop/services/audacity-pipeline.json`; le service s’arrête après la dernière surveillance quand aucun run n’est actif. Les actions de santé, inventaire, lecture des `.aup3`, consultation des sorties et préflight restent en lecture seule. Le préflight et l’enregistrement relisent le fichier et son empreinte, contrôlent le pipe Audacity et le titre exact du projet Desktop/CapCut, puis vérifient la piste choisie. `link-save`, `watch-start`, `watch-stop`, `run-approve` et `capcut-apply` exigent une approbation fraîche dans la GUI. La GUI valide les sorties dans `%LOCALAPPDATA%/TrackContent/Desktop`, recalcule taille et SHA-256, puis inscrit les opérations et artefacts dans SQLite. L’inscription des fichiers refuse plus de 10 entrées, les types non pris en charge, un WAV de plus de 2 Gio, un rapport/manifeste JSON de plus de 16 Mio, des cues de plus de 128 Mio, un SRT de plus de 64 Mio ou plus de 9 Gio au total; le remplacement d’une liaison demande sa confirmation et l’empreinte actuelle.

Quand cette passerelle est appelée par Desktop, son registre de surveillance, ses exports et ses médias de run sont rangés dans `%LOCALAPPDATA%/TrackContent/Desktop/artifacts/audacity-pipeline`; le service web conserve `work/audacity-pipeline`.

Dans la GUI, choisis l’action depuis le registre du module Audio. Après `audacity.projects`, copie le chemin et l’empreinte affichés pour renseigner l’inspection ou le préflight, puis indique l’identifiant et le nom exacts de la piste avant la liaison. L’alias `pnpm run audacity:desktop -- show audacity.projects` affiche le contrat CLI. `watch-start` surveille la piste déjà liée et conserve le snapshot de départ; `watch-status` expose les runs; `run-files` liste les fichiers de prise, rapports, variantes et transcription avec chemin, taille et SHA-256. Depuis le résultat, ouvre un fichier dans l’application Windows associée, copie son chemin ou son contenu texte, ou enregistre une copie. Le workspace permet aussi d’écouter un fichier seul ou de comparer simultanément 2 à 4 fichiers audio admissibles du même run (32 Mio maximum par source, cache WAV combiné limité à 64 Mio). Écoute la variante avant `run-approve`, qui enregistre la variante choisie et les décisions audio/transcription dans l’opération SQLite. `capcut-preflight` vérifie à nouveau le `draftId` actuellement lié et les titres exacts; `capcut-apply` refait ses gardes et ajoute les pistes avec sauvegarde, audit des miroirs et restauration en cas d’échec. La validation du son réel, la reprise après interruption et l’essai d’écriture sur une copie réelle restent à faire.

## Vectorize dans Track Content Desktop

L’écran natif reprend uniquement une photo déjà présente dans le brouillon CapCut lié. Il expose les quatre profils, le prompt facultatif limité à 600 unités UTF-16, l’aperçu, le précontrôle des dépendances et de l’espace disque, la progression, les sorties SVG/MP4/rapport/neuf poses et leur copie depuis l’application. `vectorize.run` exige une confirmation Desktop fraîche et un bail partagé `heavy-render`; `vectorize.export` exige une confirmation distincte, CapCut fermé et le verrou `capcut-write`, puis s’appuie sur l’exporteur append-only existant.

Les commandes sont référencées dans `package.json`, `tools/agent-script-registry.mjs` et `native/track-content-desktop/src/tool_catalog.rs`. Pour afficher les contrats depuis le terminal de développement :

```powershell
pnpm run vectorize:desktop -- show vectorize.preflight
pnpm run vectorize:desktop -- show vectorize.run
pnpm run vectorize:desktop -- show vectorize.export
```

  Le préflight n’installe rien. Dans Desktop, Python est résolu depuis `runtime/python/python.exe` (ou `TRACK_VECTORIZE_PYTHON` explicitement configuré), jamais depuis `.venv-video-tools` du dépôt; Node, FFmpeg et FFprobe viennent aussi du dossier `runtime` de l’installation. Le runtime doit déjà contenir VTracer et Pillow. La recette machine est décrite dans [`native/track-content-desktop/resources/vectorize-runtime-requirements.json`](../../native/track-content-desktop/resources/vectorize-runtime-requirements.json). Les dépendances ne sont pas encore embarquées dans un installateur Windows autonome; le traitement réel sur une copie et le parcours d’installation restent à valider.

## Animation 2D de personnages découpés avec OpenToonz

OpenToonz est un outil externe de préparation d'animation, pas un éditeur de montage du projet. Le choisir quand une image générée doit devenir un personnage articulé avec poses, gestes ou expressions contrôlées. Pour une image aplatie, prévoir d'abord de séparer les parties et de repeindre celles qui sont cachées; le squelette d'OpenToonz anime des éléments séparés et ne fait pas cette préparation automatiquement.

Pour une photo ou une animation stylisée courte déjà présente dans le brouillon CapCut lié, comparer d'abord le profil `personnage-plat` de Vectorize : il produit un SVG, un MP4 vertical de 5 secondes et neuf poses. OpenToonz sert au cas où l'on veut rigging, expressions ou mouvement réutilisable au-delà de ce résultat prédéfini. Dans les deux cas, garder l'image originale, la provenance, les éléments préparés et les paramètres de scène dans le dossier `production/` du projet.

Dans OpenToonz, importer les parties comme éléments séparés, poser les pivots et le squelette, puis animer un court plan test avant la série. Dans **Montage vidéo → Médias**, la carte OpenToonz ouvre les actions enregistrées `opentoonz.preflight` et `opentoonz.render` dans **Scripts agents**; elle propose aussi l’import du WebM rendu. Le panneau Media reste accessible dans le Studio, et un rendu direct demande toujours l’empreinte de précontrôle et l’approbation Desktop fraîche. Le gestionnaire Node affiche leurs paramètres : `pnpm run opentoonz:desktop -- show opentoonz.preflight` et `pnpm run opentoonz:desktop -- show opentoonz.render`.

Avant de travailler sur un projet, l’agent lance l’audit canonique du registre selon `project/AGENTS.md`. Copier le schéma [opentoonz-render-manifest.example.json](./opentoonz-render-manifest.example.json) dans `<id>/production/opentoonz/render-manifest.json` sous le dossier canonique `project/` et remplacer les exemples : `projectId`, `localProjectId`, le contexte préparé après lecture, `scenePath`, la plage, le nom de sortie, les dimensions et la demande d’alpha. Le fichier `.tnz` doit se trouver sous `production/opentoonz/scenes/` dans le dossier de projet. `context.documentsRead` énumère les documents réellement consultés; y inclure `Info.md`, `plan.md` et `users.md`, ainsi que `Prompts.md` ou `production/storyboard.md` s’ils existent et ont été lus.

Depuis la carte OpenToonz du panneau **Médias** ou le catalogue Scripts, exécuter `opentoonz.preflight` avec l’identifiant local du dossier et le chemin du manifeste relatif à la racine canonique `project/`, par exemple `00000013/production/opentoonz/render-manifest.json`. Le champ `requireAlphaChannel` doit être `true`. Le précontrôle vérifie le dossier et l’identifiant Studio dans `Info.md`, les fichiers déclarés dans le contexte, le manifeste et la scène, puis localise `tcomposer` et `TOONZROOT`. Il exige aussi FFmpeg, FFprobe, `libvpx-vp9`, le pixel format `yuva420p` et le filtre `alphaextract`; il estime l’espace pour les PNG et le WebM et vérifie les ressources. La plage est limitée à 300 images par action et la définition à 50 millions de pixels par image. Il renvoie `preflightDigest`, lié aux octets du manifeste et de la scène, aux hashes de tcomposer, FFmpeg et FFprobe, aux paramètres et à `TOONZROOT`. Reprendre ce digest avec le même manifeste dans `opentoonz.render`. Desktop demande une confirmation fraîche; le runner vérifie le bail partagé avant d’appeler tcomposer et FFmpeg sous les verrous `heavy-render` et `opentoonz-render`.

Le rendu batch utilise deux threads et s’arrête après 60 minutes au plus. Il écrit les PNG dans un dossier unique `production/opentoonz/renders/<run-id>/`, recompte les images, vérifie leur signature, leurs dimensions et le canal alpha, puis assemble `<outputName>.webm` en VP9 sans audio à la cadence déclarée dans le manifeste. La cadence de sortie doit être comprise entre 1 et 60 i/s pour rester compatible avec le Studio. La durée obtenue est `frameCount / frameRateForAssembly`. `frameRange.step` saute des dessins pendant l’échantillonnage; pour préserver approximativement la durée source avec un pas `n`, choisir une cadence de sortie égale à la cadence de la scène divisée par `n` (par exemple 30 i/s avec `step: 2` donne 15 i/s). FFprobe vérifie le conteneur, le codec, la cadence, le nombre d’images, les dimensions et la déclaration alpha; FFmpeg décode aussi un échantillon par `alphaextract`. Le rapport garde les hashes des PNG et du WebM, `opentoonz-render-report.json` et les journaux tcomposer/FFmpeg. En cas d’annulation ou d’échec, les PNG et le rapport restent disponibles pour diagnostic. Les médias référencés à l’intérieur du `.tnz` doivent rester accessibles; le précontrôle ne les énumère pas. La scène doit avoir un fond réellement transparent : le contrôle automatique confirme un canal alpha décodable, mais ne juge pas le contenu visuel de l’alpha.

Cette action rend une scène enregistrée; elle ne pilote pas les outils de rigging et ne crée pas le squelette à partir d’une image aplatie. Elle ne modifie ni CapCut ni SQLite et ne publie pas une séquence intermédiaire comme vidéo finale. Dans **Montage vidéo → Médias**, choisir **Importer le rendu WebM** et sélectionner le fichier produit; le Studio le copie dans les médias du montage, l’ajoute comme clip vidéo unique au curseur sur une nouvelle piste au-dessus du décor et conserve la cadence détectée. Vérifier le mouvement, le cadrage et la transparence dans l’aperçu. Le canevas de sortie de la composition reste opaque; l’alpha du personnage sert à le composer sur les autres pistes. Le guide reste soumis au registre, au scheduler, aux verrous et aux précontrôles de `memory/agents/02-budget-automatisation.md`.

## Retouche contextuelle d’images avec GIMP

Tout ImageMagick qui touche une image passe d’abord par GIMP, selon la [règle permanente de mémoire 03](../../memory/agents/03-video-capcut-medias.md#préparation-gimp-avant-imagemagick). La méthode créative pour les agents est décrite dans le [skill GIMP](../../.agents/skills/gimp-image-treatment/SKILL.md). Le manifeste d’exemple est [`gimp-image-treatment-manifest.example.json`](./gimp-image-treatment-manifest.example.json); copie-le dans `project/<folderId>/production/`, puis remplace les identifiants, sources relatives à `medias/<folderId>/01_sources/images/`, nom de passe, documents, rôles et décisions de scène. Les PNG/XCF vont dans `medias/<folderId>/02_generations/retouches_gimp/`; les rapports et instantanés restent sous `production/gimp-image-treatment/`.

Le runner lit un manifeste borné, vérifie `Info.md`, `plan.md`, les documents de contexte, les sources, les empreintes et la version de GIMP. Il ouvre GIMP 3 une seule fois en mode headless Script-Fu pour traiter les images séquentiellement. Chaque source reste intacte; le dossier de sortie contient un XCF éditable, un PNG sans perte par image, les couches SVG et `gimp-image-treatment-report.json`. Les images d’interface, graphiques, infographies, schémas, cartes, documents, logos et textes doivent être marqués `preserve`. Les autres images n’acceptent qu’une ou deux couches légères propres au beat; le runner rejette les paramètres répétés à l’identique dans le lot.

Précontrôle en lecture seule :

```powershell
pnpm run video:gimp-image-treatment -- run video.gimp-image-treatment-preflight --project-id projet-<id> --input projectId=projet-<id> --input localProjectId=00000013 --input manifestPath=project/00000013/production/gimp-image-treatment-manifest.json
```

Après un précontrôle réussi, l’action `video.gimp-image-treatment-apply` doit être confirmée dans Track Content Desktop. La revue visuelle reste obligatoire : dans le rapport, renseigner `review.reviewer`, `review.notes`, mettre à `true` les quatre contrôles (`nativeSize`, `protectedDetails`, `sequenceContinuity`, `signatureDistinct`), puis passer `review.status` à `approved`. Ne jamais approuver un export qui a seulement réussi techniquement.

`project/00000013/production/compose-storyboard.ps1` exige maintenant le dossier issu de GIMP dans `-PreparedFramesDir`. Il vérifie le projet, la revue, les XCF, l’empreinte source avant et après GIMP et les empreintes des PNG; ImageMagick ne reçoit ensuite que ces PNG attestés. Exemple après revue :

```powershell
powershell -ExecutionPolicy Bypass -File project/00000013/production/compose-storyboard.ps1 -PreparedFramesDir production/gimp-image-treatment/storyboard-pass-01
```

Ne saute pas le prétraitement si GIMP 3 ou son interpréteur batch manque sur la machine; le runner échoue explicitement au lieu de poursuivre avec ImageMagick.

## Motion HyperFrames dans `/tools`

Le workspace **Motion HyperFrames** de `/tools` utilise maintenant HyperFrames pour ses 121 templates classiques et 2 recettes spécialisées (chaîne multi-outils et audio/cartes animées). Le catalogue, les filtres, les cartes, les paramètres du storyboard et les formats restent partagés. Les brouillons déjà enregistrés dans l’ancien champ `templateVideo` sont lus comme solution de migration; les nouvelles modifications sont enregistrées dans `hyperframesTemplateVideo`. Accès direct : `/tools?tool=motion-hyperframes`.

Les compositions sont générées en TypeScript avec des modules séparés pour les props, le timing déterministe, le markup HTML, les styles Tailwind/CSS et l’animation GSAP. `pnpm run hyperframes:motion-css` compile le CSS partagé. Les templates Motion, Texte dynamique, Quiz vidéo, séquences Motion, Vectorization Test, Vectorize, Formation Codex et overlays disposent de compositions HyperFrames. Lors de l’audit du 7 octobre, les sources Remotion converties et leurs runners/bootstrap ont été retirés. `package.json` et `pnpm-lock.yaml` ne déclarent plus Remotion. Après le retrait des snapshots du virtual store par pnpm, les 16 répertoires physiques orphelins sous `node_modules/@remotion` ont été supprimés avec l’autorisation explicite de l’utilisateur; `node_modules/remotion`, `node_modules/@remotion` et les snapshots Remotion sont maintenant absents. Les rendus Motion terminés sont enregistrés dans les résultats du projet. Le service de rendu vérifie que le navigateur headless peut ouvrir une page avant de le sélectionner, car la présence de `icudtl.dat` ne suffit pas à garantir le lancement de certains caches Chrome.

Les comparaisons visuelles disponibles sont : Motion synthétique (SSIM 0,980914), Motion Sequences sans média (0,981296 sur 9 captures reconstruites depuis le calendrier Remotion historique), scène house-5s-pro sur fixture (0,976106 sur 10 captures, minimum 0,968978), Overlay (0,979902), Dynamic Text `clean-captions` (0,976118 sur 181 images; les six autres templates ont 7 captures chacun, moyennes de 0,946019 à 0,969591), Vectorization Test (0,988803 sur 150 images), Vectorize (0,938028 sur 9 captures), Codex Training (0,933916 sur 8 captures) et les 9 variantes Quiz (90 captures, moyennes de 0,905703 à 0,910814; les contrôles HyperFrames sont sans erreur). Le seuil est la moyenne de 0,90 par composition; des captures Quiz prises pendant la révélation sont individuellement sous ce seuil. La comparaison house-5s-pro reprend la formule de l’ancien composant avec une vidéo de fixture, pas le média du brouillon réel. Les recettes Motion avec médias réels restent à comparer. L'export complet de validation Codex Training est réussi : il compte 1 800 images, dure 60 s en 1080×1920 à 30 i/s, et son MP4 HyperFrames est conservé sous `work/`. Les captures de contrôle aux secondes 5, 30 et 55 ont été inspectées. L’ancienne limite FFmpeg d’HyperFrames (600 000 ms) interrompait l’encodage après une capture complète; `tools/hyperframes-render-service.mjs` porte maintenant le délai à 30 minutes et active l’encodage par lots. Le parseur de progression accepte les retours chariot. Après validation, le bundle Remotion compilé du Codex a été supprimé; les anciens rendus de production et leurs manifestes restent historiques et ne sont pas remplacés. Les validations n’ont pas exécuté de tests applicatifs.

Les validations complètes peuvent être lancées depuis Track Content Desktop ou par `approve-run` pour les actions autorisées dans le registre. `approve-run` exige un `--project-id` explicite et le texte d’autorisation de l’utilisateur; le reçu est lié au script, au projet et à l’empreinte des paramètres. Le runner permet aux rendus `heavy-render` d’attendre jusqu’à deux heures pour le budget partagé. Exemple avec un délai CLI de quatre heures, couvrant l’attente et le rendu :

```powershell
pnpm run agent:scripts -- approve-run video.codex-training-validation-render --project-id cli-local --approval-text "J’autorise le rendu de validation Codex dans work/codex-training-hyperframes-validation avant suppression des éléments Remotion correspondants." --wait-timeout-ms 14400000
```

Ces actions utilisent des dossiers fixes sous `work/`, le verrou `heavy-render` et l’annulation Desktop. Un rendu peut durer jusqu’à 90 minutes; le runner peut attendre jusqu’à deux heures pour obtenir les ressources, et l’exemple CLI laisse quatre heures pour couvrir la file et le rendu. Elles ne remplacent aucun livrable dans `project/00000004/production/` ou `public/demos/` et ne touchent à aucun brouillon CapCut. HyperFrames garde temporairement son artefact de service sous `public/demos/hyperframes-renders/`, que le runner supprime après un rendu réussi; les MP4, WebM et manifestes finaux de validation restent sous `work/`. Le job Codex `1309e305-ff22-48df-8869-b428bf7585cb` correspond à une ancienne tentative interrompue par le redémarrage du service; il ne représente pas l’export complet réussi documenté ci-dessus.

## Orchestration Script → Vidéo, contrôle qualité et preview borné

Le pipeline complet est documenté dans [`memory/agents/13-pipeline-script-vers-video.md`](../../memory/agents/13-pipeline-script-vers-video.md) et [`.agents/skills/tc-domain-pipeline-and-audit/references/script_to_video_pipeline.md`](../../.agents/skills/tc-domain-pipeline-and-audit/references/script_to_video_pipeline.md) :

- **Routage et ingestion multi-sources** : `node tools/script-visuals-orchestrator.mjs plan-route` et `ingest-acquired` (enregistrés dans `tools/agent-script-registry.mjs` sous `video.script-visuals-route` et `video.script-visuals-ingest`, script `pnpm run video:visuals-orchestrate`).
- **Collecte Google Flow CEF** : `node native/track-content-desktop/agent-control.mjs flow-batch-plan --from-routing <routing.json>` puis `node native/track-content-desktop/agent-control.mjs flow-collect <collect.json>`.
- **Contrôle qualité bloquant et règle Zéro image fixe** : `editing-studio script-visuals check <project-id> [--composition-id <id>] [--act <act-id>] [--strict]` (également vérifié avant `--confirm` sur `transfer-all`).
- **Rendu progressif borné (≤ 180 s par tranche, paliers `144p` / `240p` / `360p`)** : `editing-studio timeline preview <request.json>` écrit le MP4 dans `medias/<folderId>/04_rendus/{animatics_144p|previews_240p|previews_360p}/` et le reçu JSON dans `project/<folderId>/production/renders/`.
