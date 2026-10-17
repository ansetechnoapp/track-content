# CapCut, vidéo et médias

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

Pour concevoir, animer ou critiquer des scènes graphiques vidéo, appliquer aussi [Motion design — méthode et bibliothèque des agents](./11-motion-design.md). Ce guide route vers la méthode créative; la présente page reste propriétaire de la finition et des passes de livraison.

## Règles CapCut et vidéo

### Légendes Pro et conversion automatique

- Quand un agent détecte dans un brouillon CapCut des légendes Pro (légendes automatiques issues de la reconnaissance CapCut, matériaux `subtitle` portant `recognize_task_id` ou textes portant ces marqueurs), il doit automatiquement appliquer l’outil « Transformer les légendes automatiques en textes standards » (`/tools?tool=reuse`, service `tools/capcut-caption-conversion-service.mjs`) si la conversion n’a pas encore été appliquée à ce brouillon.
- Vérifier d’abord le pré-contrôle : la conversion est déjà appliquée si une piste de textes standards `Track Content · Textes standards ·` existe déjà et que les textes de cette piste sont dépourvus de marqueurs Pro (`needsSimpleTextRepair: false`). Dans ce cas, ne pas relancer l’opération.
- La conversion ajoute une piste de textes standards dans le même projet, masque les légendes sources sans les supprimer et laisse les autres pistes intactes; elle exige CapCut fermé.

### Éditeur et ressources

- Pour trouver et acquérir des B-rolls, tracer les licences, repérer une référence YouTube/Clip.Cafe ou établir des coupes timecodées, appliquer aussi le guide propriétaire [Recherche de médias, B-roll et repérage timecodé](./10-recherche-medias-broll.md). Il distingue les fournisseurs d’acquisition réellement actifs des sites utilisables comme références seulement.
- Utiliser exclusivement CapCut comme éditeur de montage vidéo.
- Kdenlive est interdit dans ce projet : ne pas l’installer, le configurer, le vérifier, le proposer ni développer de workflow autour de lui. CapCut est l’éditeur actuellement retenu.
- Si une décision future oriente le projet vers Kdenlive, supprimer du dépôt toutes les références, commandes, scripts et intégrations Kdenlive avant d’appliquer ce changement.
- Ne pas proposer un autre logiciel comme éditeur de montage pour ce projet.
- La stratégie visuelle d'une production se décide moment par moment, après analyse rythmique et émotionnelle de l'audio et du texte validés (tons, rythmes, moments forts). Elle ne se limite pas au duo « génération d'image + HyperFrames » : image générée, illustration, image et illustration combinées, vidéo ou partie précise de vidéo recherchée sur internet, titres, formes, schémas et transitions natifs CapCut, ou tout autre traitement pertinent. La vidéo doit rester animée de début à fin, quel que soit le moyen retenu ; l'obligation est contrôlée image par image par la famille « Vie des surfaces et maintien de l'attention » de la section « Finition des petits détails » de ce document.
- Les ressources déjà présentes dans le projet CapCut sélectionné restent la base par défaut ; l'import de médias externes est autorisé pour un moment choisi, à condition que chaque média externe documente sa source et son repérage exact (instant) dans le dossier de production.
- Pour la recherche de B-roll et les références, appliquer le [guide propriétaire](./10-recherche-medias-broll.md) et [07 — collaboration et navigateur autorisé](./07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé). Une clé API absente ne bloque que cette route API.
- Pour publier, créer ses propres images : le texte incrusté dans les pixels d’une vidéo d’un autre créateur n’est pas une ressource du projet, et une source étrangère ne se nettoie pas pour devenir un livrable.
- Les outils externes peuvent servir à générer ou convertir des éléments avant le montage, mais le montage final doit être réalisé dans CapCut.

### Export dans le projet courant

- Toute écriture dans un brouillon CapCut exige CapCut fermé : conversion de légendes, ajout de pistes, export de scènes produites par script, split ou retrait. Aucune de ces opérations ne peut tourner éditeur ouvert.
- Exporter le résultat dans une nouvelle piste de la timeline du projet CapCut courant.
- Ne pas perturber, écraser, déplacer ou supprimer les pistes déjà existantes.
- Les contrats d’export par outil (schéma supporté, miroirs, snapshots et restauration, manifeste) sont décrits dans `project/AGENTS.md` § « Export CapCut des scènes produites par scripts ».

### Voix de synthèse

- Edge TTS est le moteur par défaut pour toutes les auditions et narrations générées. En cas d’erreur réseau, vérifier le service, effectuer au plus une nouvelle tentative Edge TTS si aucune donnée audio n’a encore été reçue, puis signaler l’échec si Edge reste indisponible.
- **Voix par défaut** : quand rien ne précise la voix, l’agent utilise la voix féminine française Edge TTS `fr-FR-VivienneMultilingualNeural`, c’est-à-dire la clé `female` du catalogue. Ordre de priorité, du plus fort au plus faible : voix demandée par l’utilisateur dans la conversation, voix de l’audition approuvée dans le registre (la narration complète reprend cette voix), voix consignée dans le dossier de production, puis Vivienne. Une voix marquée `rejected` ou `interdit` ne peut jamais devenir un défaut.
- Portée de ce défaut : il vaut pour le français. Pour un texte dont la langue est déclarée ou détectée comme non française, la clé `female` reste le défaut mais se résout à la voix féminine de cette langue; ne jamais forcer Vivienne sur un texte non français, une voix française prononce mal les autres langues. Le propriétaire technique du défaut est unique : `TTS_DEFAULT_VOICE_KEY` dans `tools/tts-voice-catalog.mjs`, repris par les valeurs initiales de l’outil Voix web et du Desktop natif. Aucun script, schéma ni interface ne re-déclare une autre voix par défaut.
- **Aucune permission à demander pour générer un audio** : dès qu’une tâche a besoin d’un audio (audition ou narration), l’agent lance la synthèse lui-même avec la voix par défaut, sans demander quelle voix utiliser ni attendre une autorisation pour exécuter la génération. Il ne pose une question de voix que si l’utilisateur a exprimé une exigence contraire ou si le dossier documente une autre voix.
- Cette exemption ne transfère aucune décision à l’agent : la confirmation du texte avant narration complète, la publication `pending` et le choix explicite dans « À écouter et valider » avant la narration complète et avant toute insertion CapCut (portes `status` = `approved` et `continue_allowed` = `true`), et l’autorisation explicite requise pour Kokoro restent dues. Générer sans permission ne veut pas dire approuver à la place de l’utilisateur.
- Application technique de cette exemption : `tools/agent-script-runner.mjs` (`hasVoiceAuditionGate`) ne demande aucune approbation humaine pour `audio.voice-audition`, dont le contrat est pourtant contrôlé (`risk: write`, artefacts projet enregistrés, verrou `voice-tts`, aucune écriture CapCut ni SQLite native). Le flux `audio.tts-generate` garde sa confirmation dans Track Content Desktop parce que la demande y est préparée par l’utilisateur dans le module Voix. Les demandes Desktop `voice-tts` conservent `voice` obligatoire (schémas v1/v2) : le défaut s’applique aux chemins qui n’ont pas de notion de voix, pas aux contrats stricts.
- L’agent génère lui-même les auditions demandées et les rend écoutables dans Track Content; il ne demande jamais à l’utilisateur de remplir le formulaire ni de déclencher la génération. L’utilisateur écoute, choisit et valide; aucune narration complète ne part avant ce choix explicite. Une audition est un extrait représentatif (au moins une ouverture et un passage chiffré). Les résultats marqués `rejected` ou `interdit` ne sont jamais réutilisés, même s’ils sont techniquement corrects.
- Toute audition ou narration à valider est publiée `pending` dans le même registre de résultats, puis apparaît dans **Outils web → Vue d’ensemble → À écouter et valider** et dans **Desktop natif → Voix → À écouter et valider**. Les deux interfaces interrogent ce registre en continu et écrivent le même événement `voice-review-decision` avec les identifiants exacts du groupe, du choix et des artefacts. Ne jamais enregistrer une deuxième décision dans SQLite native. L’espace natif intègre l’écoute audio et indique clairement que l’agent attend le choix. Ne jamais demander à l’utilisateur de chercher un MP3 dans un dossier ou dans « Derniers résultats ». Les scripts CLI obtiennent `owner_key` depuis la session Desktop locale (`/api/desktop/session`) avant toute écriture; sans preuve, garder l’exécution isolée au terminal et ne pas utiliser `desktop` comme propriétaire des résultats Web. Après une décision depuis l’une ou l’autre interface, l’agent relit le statut avec `audio.voice-review-status` ou `audio.voice-narration-review-status` avant de continuer, et ne poursuit que si `status` vaut `approved` et `continue_allowed` vaut `true`.
- Après une voix validée depuis le Web ou le Desktop natif, l’agent génère la narration complète avec `audio.voice-narration`, qui reprend exactement la voix, la langue, le profil et les réglages du batch approuvé et publie le MP3 comme nouveau résultat `pending` dans le même registre. L’agent attend ensuite la décision partagée avec `audio.voice-narration-review-status`, en ne reprenant le travail que si `status` vaut `approved` et `continue_allowed` vaut `true`, avant de minuter ou d’ajouter des pistes. Une décision déjà enregistrée dans une interface ne doit pas être demandée une seconde fois dans l’autre. Garder le flux `audio.tts-generate` pour les demandes autonomes explicitement préparées dans le Desktop natif.
- **403 Microsoft sur Edge TTS (constaté le 15 octobre 2026, dossier `00000010`)** : toutes les synthèses peuvent échouer en `WSServerHandshakeError: 403` vers `speech.platform.bing.com` alors même que `/api/speech/tts/health` répond `ready` et que le port 8789 est en écoute. Cause observée : le paquet `edge-tts` du `.venv-tts` partagé en retard sur la rotation du jeton Microsoft (7.2.8 installé, 7.3.1 disponible). Réflexe avant toute autre hypothèse : `pip show edge-tts` puis `pip index versions edge-tts` dans ce venv, puis installer la version disponible **dans le même venv** (aucun redémarrage du service, un python étant lancé par requête). Ce n’est ni un motif pour basculer sur Kokoro ni une panne définitive du service.
- **Fausse divergence d’owner (constatée le même jour)** : `tools/agent-script-manager.mjs` sonde `/api/desktop/session` avec un délai de 2,5 s et, sur dépassement, retombe silencieusement sur l’owner `terminal` ; le script d’audition compare ensuite cet owner à celui de la session et échoue sur « Le propriétaire du gestionnaire de scripts ne correspond pas à la session Desktop ». Latence mesurée sur ce poste : 1,3 à 3 s. Parade : appeler le endpoint une fois pour le préchauffage juste avant le `run`, puis relancer. Ne jamais en conclure que la session ou le `owner_key` est invalide, et ne pas générer avec l’owner `terminal` : les lecteurs n’arriveraient pas dans « À écouter et valider ».
- Pour écouter la narration complète, garder l’audit intégral du texte et du MP3, mais traiter les WordBoundary comme provisoires : si leur nombre diffère du nombre de mots, signaler l’écart, ne pas proposer le SRT comme prêt et ne pas l’utiliser dans CapCut. L’écoute utilisateur précède la réparation/validation des timecodes.
- Pour les écritures vocales, l’exception couvre exactement deux scripts. `audio.voice-audition` s’exécute sans approbation préalable parce qu’il ne produit qu’un extrait `pending`. `audio.voice-narration` n’autorise son runner qu’avec le contrôle de revue référencé dans le registre et vérifie un évènement d’approbation utilisateur exact avant toute synthèse. Aucun des deux résultats ne cesse d’être publié `pending`; cette exception vocale n’autorise aucun changement CapCut ni aucune écriture directe SQLite native. La remise des propositions visuelles dans le logiciel suit [07 — collaboration dans le Studio](./07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé).
- Ne jamais basculer automatiquement vers Kokoro. Kokoro est une option distincte qui ne s’utilise que si l’utilisateur le demande explicitement ou après avoir demandé puis obtenu son autorisation explicite. Une panne Edge TTS n’est pas une autorisation. Le chemin d’option s’appelle `audio.kokoro-fr` : son script exige une source d’autorisation (`demande-explicite` ou `permission-explicite`); ce champ est une trace, il ne remplace pas la vérification que la demande existe réellement dans la conversation.
- Cette section est l’autorité unique de la politique vocale. `project/AGENTS.md` et `tools/video-production/README.md` n’en donnent que des applications ou des procédures de lancement; en cas de divergence, ce texte prime.

### Densité d’images

- Portée : la densité chiffrée ci-dessous s’applique à un clip préparé pour un service image-vers-vidéo, c’est-à-dire documenté par des images de repère ordonnées remises à un générateur (Flow, Meta AI ou tout fournisseur équivalent). Le déclencheur est la méthode, pas le nom du service.
- Hors portée : animation HyperFrames faite d’illustrations fixes, fonds et cartes de données rendus par le code, titres, formes et transitions natifs CapCut. Le nombre d’images y suit le rythme narratif du montage, jamais une cadence fixe.
- Pour chaque clip image-vers-vidéo de 8 secondes, préparer exactement 12 prompts image distincts, un par image de repère du clip.
- Structure du dossier, valable dès qu’un clip est storyboardé, avec ou sans générateur : ranger chaque clip/scène dans son propre fichier avec ses images de repère et son prompt vidéo de 8 secondes; ne pas présenter les images d’un clip comme plusieurs clips. Pour N clips image-vers-vidéo, prévoir N fichiers, 12 × N prompts image et N prompts vidéo. Exemple : 9 clips = 9 fichiers, 108 prompts image et 9 prompts vidéo.
- Cette convention remplace les anciennes règles « 9 images pour 5 secondes » et « 120 images par minute ». Calculer le besoin à partir du nombre de clips image-vers-vidéo planifiés de 8 secondes; la durée totale reste une décision de montage.

### Workflow recommandé

- Ne jamais supposer que l’utilisateur veut une vidéo entièrement générée. Avant de produire les médias, proposer plusieurs approches et recommander un mélange adapté au sujet.
- Présenter notamment : démonstration réelle de l’application si une capture source est disponible; titres, formes, schémas et animations natifs de CapCut; images fixes originales avec mouvement de caméra dans CapCut; clips image-vers-vidéo ciblés; approche hybride.
- Pour une formation à un logiciel, privilégier une combinaison de démonstration réelle, d’annotations animées dans CapCut et de schémas simples. Garder la génération vidéo comme option pour les plans où elle apporte une valeur claire, pas comme hypothèse pour tout le montage.
- Les 12 prompts image et le prompt vidéo par clip décrivent le dossier de préproduction; ils n’imposent pas de générer toutes les images ni toute la vidéo avec l’IA.
- Si le concept s’y prête, retenir 5 à 10 clips image-vers-vidéo de quelques secondes à partir des images originales du projet; sinon, retenir une approche mêlant démonstration, images et animation native dans CapCut. Ce mode se prépare ici et s’exécute selon les chemins du la section « Références techniques et chemins exécutables » de ce document : l’agent livre l’image originale et son prompt, la génération reste une action de l’utilisateur.
- Réaliser le montage final dans CapCut au format confirmé dans le plan de production; ne pas imposer le 9:16 si le brief ou le canal n’en demande pas.
- Utiliser FFmpeg uniquement pour les conversions ou les contrôles techniques, jamais comme éditeur de montage.
- Utiliser uniquement une musique de la bibliothèque TikTok ou une piste dont la licence autorise l’usage.

### Création sans vidéo de référence et boucle de travail efficace

- Sans référence vidéo, commencer par le problème de communication : public, promesse en une phrase, contexte de diffusion, durée, ton, faits à transmettre et action attendue. Séparer les faits confirmés des hypothèses avant de bâtir les scènes.
- Faire une recherche web ciblée avant d’inventer les détails : sources officielles pour les faits et le fonctionnement d’un produit; documentation primaire pour les outils; références visuelles de qualité pour étudier hiérarchie, rythme, typographie, matière, caméra et transitions. Noter les URL directes, la date de consultation et les faits ou principes réellement retenus. Extraire des principes, puis composer une direction originale; ne pas copier une réalisation trouvée.
- Distinguer recherche et acquisition de médias. Les contraintes de la section « Éditeur et ressources » restent applicables aux téléchargements; ne pas utiliser la recherche visuelle comme prétexte pour contourner les chemins contrôlés du projet.
- Avant la production complète, écrire une direction visuelle courte et un storyboard/animatic : progression narrative et émotionnelle, beats, composition, porteur d’attention, son, mouvement et raccord de chaque plan. Fixer quelques règles réutilisables de couleur, typographie, formes, traits, lumière et easing.
- Choisir la matière plan par plan : capture réelle, vidéo, image fixe animée, illustration codée, formes CapCut, clip image-vers-vidéo ou combinaison. Une image générée directement est une ressource fixe; elle n’est pas une animation. La densité de repères de 12 images est réservée aux clips image-vers-vidéo concernés et ne s’étend pas aux autres méthodes.
- Prototyper d’abord le plan ou le mouvement le plus risqué (personnage, interface, morphing, caméra ou matière) sur un échantillon représentatif. Ne pas construire toutes les scènes avant d’avoir vérifié la direction visuelle et la faisabilité des gestes qui définissent le film.
- Prioriser les risques par impact visuel et coût de reprise : résoudre d’abord les plans qui fixent l’identité du film ou conditionnent plusieurs scènes; ne pas polir une texture avant d’avoir validé le cadrage, le rythme et la transition.
- Pour gagner du temps, travailler par passes : histoire et rythme, puis blocking et transitions, puis détails, puis finition image/son. Regrouper les corrections liées avant un rendu coûteux; utiliser d’abord les scripts et outils disponibles, et ne créer un nouvel outil que si le besoin est récurrent. Avant un rendu complet, vérifier les entrées, le manifeste, les dépendances et les constantes de code; une modification textuelle large non relue a déjà provoqué une référence `FONT` autoréférente et un rendu bloqué.
- Ne pas régler une transition sur une planche à 1 i/s : cette cadence sert à inventorier les grandes scènes, pas à mesurer un morphing. Pour le mouvement, échantillonner plus dense (10 i/s ou davantage selon la vitesse), aligner les comparaisons sur les mêmes images décodées quand les horodatages divergent, et contrôler le MP4 effectivement rendu. Après un groupe de corrections, les planches ciblées accélèrent l’inspection, mais ne remplacent pas la lecture complète et l’écoute. Pour gagner du temps, approfondir les séquences à risque sans examiner chaque frame de passages simples; ne jamais réduire le contrôle de sa propre sortie à un échantillon plus léger que celui consacré à la source.
- Sans source vidéo, comparer la sortie au brief, au storyboard, aux faits vérifiés, à la direction visuelle et au rythme sonore; avec une source, contrôler aussi ses images. Dans les deux cas, un rendu de code ou une piste audio copiée ne prouve pas la qualité perceptible. Enregistrer le rendu précis, sa provenance, les écarts observés et les contrôles encore absents.

## Références techniques et chemins exécutables

### Préparation obligatoire

- Consulter `OUTILS_VIDEO_OPEN_SOURCE.md` avant de choisir ou d’installer un outil. Ce fichier est l’autorité unique de l’analyse de la machine (§1-§2) et du catalogue d’outils open source (section 3 de `OUTILS_VIDEO_OPEN_SOURCE.md`) : son contenu n’est pas recopié ici.
- Conséquence exécutoire, valable tant que la machine ne change pas : aucun GPU dédié, donc la génération locale régulière de vidéo IA n’est pas un chemin de production de ce projet.

### Chemins de média réellement exécutoires par un agent

- Pour l’exécution et le statut des fournisseurs, suivre le [guide de recherche de médias](./10-recherche-medias-broll.md) et le [contrat Sites](../../native/track-content-desktop/docs/sites-integration.md). Le navigateur MCP autorisé peut repérer YouTube/Clip.Cafe lorsque CEF est indisponible. Distinguer téléchargement public, export de transcription navigateur, distribution de l’auteur et adaptateur API natif.

Un agent ne s’engage sur un média que par un chemin qu’il peut lancer et vérifier lui-même. Pour la recherche média, le navigateur contrôlé est autorisé par la décision ci-dessus. État vérifié de ce dépôt :

- Médias existants : API Sites Pexels/Pixabay lorsque ses clés sont présentes; parcours publics testés Pexels, Pixabay et Mixkit; références Clip.Cafe; transcription YouTube par outil navigateur et fichiers/SRT autorisés publiés par l’auteur. L’outil enregistré `video.media-research-review` contrôle la provenance et prépare une galerie; voir le guide propriétaire.
- Image fixe, mouvement et rendu : suivre le [contrat du moteur officiel et des chemins historiques](./08-remotion-hyperframes.md) et le [guide d’exécution vidéo](../../tools/video-production/README.md); titres, formes, schémas et transitions natifs CapCut, extraction d’images sur un brouillon lié.
- Voix : les scripts du registre (la section « Voix de synthèse » de ce document).
- **Générer une image ou un clip image-vers-vidéo n’est pas un chemin agent** : aucun script de `tools/agent-script-registry.mjs` et aucun parcours Sites ne le font. Les services de ce type (Pika, Firefly, Runway, Luma, Flow, Meta AI) ne sont pas des surfaces que l’agent peut consulter ou piloter ; y passer violerait l’interdiction du navigateur décrite dans [Budget, espace de travail et automatisation](./02-budget-automatisation.md).

Quand la stratégie visuelle (la section « Éditeur et ressources » de ce document, « Workflow recommandé ») retient une image générée ou un clip image-vers-vidéo, l’agent prépare l’image originale et le prompt exact conforme au la section « Règles de rédaction des prompts vidéo » de ce document dans le dossier de production, puis déclare explicitement que la génération est une **action de l’utilisateur, hors des chemins automatisables du projet**. Il ne promet aucun résultat, ne qualifie rien de vérifié tant que le fichier n’est pas revenu, et ne cherche pas un autre site à la place. Le média obtenu revient ensuite comme tout média externe (la section « Éditeur et ressources » de ce document).

- Les faits datés du 20 août 2026 (offre image-vers-vidéo gratuite, vidéo de référence analysée, leçon de l’animatic FFmpeg) sont dans `memory/2026-10-07/agents-section-4-dated-facts.md` : ce sont des observations, et non des consignes.

## Finition des petits détails

Cette section est propriétaire de l’exigence de finition pour toute production de contenu vidéo, quel que soit le moyen (montage CapCut, composition Canvas/WebCodecs, animation codée, médias importés). Les contrats techniques du moteur restent dans [Moteur vidéo Canvas/WebCodecs](./08-remotion-hyperframes.md) : cette section n’ajoute aucune règle d’encodage, elle interdit de clore une réalisation avant la passe de finition.

### Principe directeur

À garder en tête dès qu’il s’agit de motion design, avant toute décision de finition :

> Le motion design, chez un expert, n’est pas « du graphisme qui bouge » : c’est l’orchestration de l’attention dans le temps. Le livrable n’est pas une suite d’images jolies, c’est un parcours — à chaque milliseconde, le spectateur doit savoir où regarder, pourquoi, et ce qui va arriver ensuite. D’où le mot design : il y a un problème de communication et des contraintes, pas seulement un goût.

- Le contrôle de base d’un plan n’est donc pas « est-ce joli ? » mais : un élément désigné à regarder, une raison d’y regarder, et une promesse de ce qui vient après. Les trois doivent pouvoir être nommés sur chaque plan.
- Le mouvement étant ce qui capte l’attention en premier, le nombre d’éléments mobiles est une décision de hiérarchie, pas d’ornement : ajouter du mouvement ailleurs que sur le porteur désigné baisse l’attention au lieu de la tenir.

### Critère général

Le défaut à corriger n’est pas un élément précis : c’est l’arrêt à la première approximation fonctionnelle. « Le bon contenu au bon moment » ne conclut pas une réalisation. La règle de décision est : **dès qu’un élément est un placeholder là où il pouvait être la vraie chose, il reste à faire.** Ce critère s’applique à toutes les familles ci-dessous, pas seulement aux icônes.

### Familles à contrôler

- **Symboles et tracés.** Tout signe porteur de sens est dessiné, pas composé avec un caractère de police : icônes, chevrons, flèches, coches, fermetures, menus, points d’enregistrement, logos de marque, guillemets typographiques, unités. Un glyphe Unicode tenant lieu de tracé se lit comme une approximation, et elle est d’autant plus visible que le bon tracé existe déjà ailleurs dans le même projet.
- **Système de valeurs.** Rayons, poids de trait, espacements, corps de texte et opacités proviennent d’une rampe courte de quelques paliers, réutilisée. Un nombre retapé à chaque appel produit un rendu où rien ne se répète, perçu comme du bricolage même sans que le spectateur sache le nommer.
- **Lumière et matière.** Ombre douce sous toute surface censée flotter, ombre de contact, dégradé de dessus sur un relief, reflet intérieur, vignette, grain ou dither sur tout aplat. Un aplat tenu sans grain sur des milliers de frames est mort et vire au banding.
- **Typographie fine.** Formes de lettres réelles et non la police de repli du système ; centrage optique et non géométrique ; jeu de graisses complet ; suivi (tracking) sur les petits corps et les capitales ; chiffres tabulaires dès que des nombres s’empilent en colonnes.
- **Micro-mouvement.** Asymétrie entre l’entrée et la sortie, overshoot et stabilisation sur ce qui arrive, anticipation sur ce qui part, et décalage (stagger) entre éléments d’un même groupe. Un easing unique pour tout le film et des groupes apparaissant sur un seul frame sont la signature d’une fabrication automatique.
- **Vie des surfaces et maintien de l’attention.** Aucun instant d’une vidéo ne doit être mort : sur chaque plan, y compris pendant un maintien, au moins un élément continue de se déplacer et porte l’attention du spectateur — variation d’échelle infime, dérive lente, pulsation, clignotement d’un curseur, ondulation d’un personnage, grain animé, balayage lumineux, révélation d’un texte. Ce porteur est unique à un instant donné : faire bouger plusieurs éléments au même niveau d’amplitude ne renforce pas l’attention, cela la dilue. Un plan où plus rien ne bouge se lit comme un arrêt sur image et relâche l’attention : c’est un défaut de finition, pas un choix de rythme. Cette obligation rend vérifiable l’exigence « la vidéo doit rester animée de début à fin » de la section « Éditeur et ressources » de ce document, image après image, et non déclarée.
- **Respirer n’est pas tout figer.** Un temps de pause voulu se traite en déplaçant le porteur d’attention sur une autre couche (une légende qui se révèle, un audio qui prend le relais, une respiration lente sur un seul objet), jamais en immobilisant tous les éléments du cadre à la fois.
- **Transitions.** Privilégier le raccord objet→objet (une forme devient la suivante, un contenant se contracte dans son contenu) quand la référence le montre, plutôt que réduire tous les changements de plan à un fondu d’alpha. Les chevauchements de timing entre scènes sont chorégraphiés, jamais subis.
- **Positionnement mesuré.** Tout ce qui dépend du contenu — curseur, surlignage, barre de suppression, bulle épousant sa phrase, soulignement, troncature avec points de suspension — se calcule à partir de la mesure du contenu rendu, pas d’une coordonnée devinée. Un seul standard de mesure s’applique partout dans une composition.
- **Crédibilité des props.** Tout élément vérifiable par un spectateur qui connaît le sujet doit être juste : numéros de version, noms, cohérence entre ce qui est affiché à l’écran et le sujet déclaré, arithmétique des tableaux, plausibilité des horodatages et des identifiants. Un détail de crédibilité faux coûte plus cher qu’un détail absent.
- **Finition de rendu et son.** Traits d’un pixel alignés sur la grille avant toute mise à l’échelle, ratio de device et espace coloré déclarés, aucun mélange d’alpha laissé implicite. La bande-son fait partie de la finition : cuts calés sur les temps, appuis sur les entrées, effets et clics là où l’action en montre un. Une piste audio réutilisée sans avoir été écoutée n’est pas une piste terminée.

### Passe de relecture obligatoire

- **Le budget de relecture d’une sortie est au moins égal au budget de relecture de sa source.** Analyser une référence image par image puis ne contrôler sa propre production qu’une seule fois est une faute de méthode, pas une limite de compétence ; c’est l’origine documentée de notes éditoriales très basses sur des rendus pourtant complets.
- Avant d’annoncer un rendu terminé, exécuter les trois passes et les consigner : **plein zoom** sur un élément unique tenu dix secondes (tout élément qui passe de « correct » à « placeholder » au zoom est à refaire) ; **plan figé** sur chaque maintien, en désignant pour chacun l’élément qui porte l’attention — si aucun élément mobile ne peut être nommé, le plan est en défaut ; **sans le son** (le montage doit rester lisible) puis **avec le son** (les appuis doivent exister).
- Comparer la sortie à la source, image à image, sur les passages revisités, et **consigner l’écart restant** dans le dossier de production au lieu de le laisser implicite ou de le déclarer résolu.
- Distinguer ce qui est mesuré de ce qui est inféré : une observation à faible cadence d’échantillonnage sur une source ne permet pas d’affirmer son mouvement, l’échelle de ses vecteurs ou ses durées de fondu. Rééchantillonner plus dense avant de bâtir une passe de finition sur ces paramètres.
- Aucun rendu de livraison, aucun import dans un brouillon CapCut et aucune mention « terminé » dans un plan de production ne précède ces trois passes. Une exemption se justifie dans le dossier de production et ne s’étend pas aux tâches suivantes.

## Règles de rédaction des prompts vidéo

Tous les prompts vidéo doivent être extrêmement précis et détaillés. Ils doivent décrire :

- la scène de référence ;
- l’identité et la position des personnages ;
- les vêtements et les objets à préserver ;
- les actions dans l’ordre, avec leur durée et leur rythme ;
- les mouvements de caméra ;
- la continuité entre les images ;
- la physique réaliste ;
- les contraintes de cadrage.

Chaque prompt doit aussi interdire explicitement :

- le morphing ;
- les visages ou les mains déformés ;
- l’apparition de nouveaux personnages ou objets ;
- les changements de vêtements ou de décor ;
- les mouvements brusques ;
- les coupes ;
- le texte et les logos ;
- les rénovations instantanées.

Ne jamais utiliser un prompt générique lorsque des détails observables peuvent être indiqués.

## Interface web de l’application existante

Pour l’application web existante, toute image, tout prompt ou tout résultat que l’utilisateur doit consulter, copier ou récupérer doit être disponible depuis son interface web. Pour le nouveau logiciel natif, l’équivalent doit être consultable, copiable ou téléchargeable depuis l’application de bureau; une page web n’est pas requise.

L’interface doit :

- afficher clairement l’image concernée ;
- afficher le nom ou l’étape correspondante ;
- proposer une action de copie ou de téléchargement depuis cette même interface.

Ne pas demander à l’utilisateur de retrouver ces éléments dans un dossier local, un fichier temporaire, une autre conversation ou un outil externe. Les outils externes servent uniquement à la génération ou au montage après récupération depuis l’interface.

La même exigence vaut pour la mémoire et pour tout élément de `project/` : quand `memory/index.md`, un compte rendu ou un document de dossier est utile à l’utilisateur, l’interface web ou l’application de bureau doit le montrer et permettre d’en copier ou télécharger le contenu. Un fichier local ou un outil externe ne remplace jamais cet accès.
