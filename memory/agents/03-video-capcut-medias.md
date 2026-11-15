# CapCut, vidéo et médias

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

Pour concevoir, animer ou critiquer des scènes graphiques vidéo, appliquer aussi [Motion design — méthode et bibliothèque des agents](./11-motion-design.md). Ce guide route vers la méthode créative; la présente page reste propriétaire de la finition et des passes de livraison.

## Règles CapCut et vidéo

### Résolution des rendus de travail et du rendu final

Cette section est l'autorité unique de la politique de résolution des rendus calculés localement sur le PC pour toutes les productions Track Content, tous moteurs et outils de montage confondus. Les nouvelles vidéos intermédiaires (essais, scènes, transitions, variantes, aperçus complets et exports de revue) utilisent exclusivement les trois paliers ci-dessous. Les fichiers historiques et les médias sources conservent leur définition et leur provenance.

**Règle pratique :** pendant le travail local, réduire seulement la définition de la vidéo de travail pour accélérer les itérations; garder les images, médias et compositions sources en qualité native. Quand l’aperçu est satisfaisant, recalculer le rendu final en haute définition depuis ces sources. La puissance du PC influe sur le temps de calcul, pas sur la définition finale attendue. Cette règle ne réduit pas la qualité à demander aux sites ou services qui calculent leurs images ou vidéos dans le cloud : utiliser les options de qualité propres à ces services.

| Palier | Usage et décision attendue |
|---|---|
| **144p — brouillon rapide** | Animatic, ordre des scènes, durées, placement des grandes masses, première vérification de narration et de synchronisation. Adapté aux essais nombreux et aux premières lectures complètes. Ne permet pas de valider la lisibilité des petits textes ni la finition. |
| **240p — travail courant, par défaut** | Itérations sur les animations, trajectoires, enchaînements, transitions, cadrage et synchronisation son/image; revue habituelle des scènes et de la vidéo complète. Choisir ce palier lorsque l'objectif ne demande ni simple blocking ni contrôle des détails. |
| **360p — revue approfondie avant rendu final** | Typographie, sous-titres, graphiques, interfaces et scènes denses; masques, contours et transitions à risque. Dernière lecture intégrale avec et sans son, une fois les corrections regroupées. C'est le plafond des vidéos intermédiaires; il ne certifie pas la netteté du futur master. |

- Choisir le palier selon **ce qu'il faut vérifier**, jamais selon la seule durée ou le numéro de version. Commencer au plus petit palier suffisant; monter d'un palier quand un défaut devient impossible à juger. Rendre d'abord l'extrait concerné; une correction locale ne justifie pas automatiquement de recalculer toute la vidéo. Consigner le palier et le motif dans le rapport de rendu ou la revue existante.
- `p` désigne ici le **petit côté**, y compris en vertical : paysage 16:9 = **256 × 144**, **426 × 240**, **640 × 360**; portrait 9:16 = **144 × 256**, **240 × 426**, **360 × 640**. Pour un autre ratio, fixer le petit côté au palier et arrondir l'autre à un nombre pair. Préserver les proportions par une échelle uniforme; si nécessaire, absorber l'arrondi par une marge de moins de deux pixels, sans étirement ni recadrage du contenu.
- Préparer la composition pour **60 images/s** et conserver cette cadence dans les vidéos de travail pour juger le mouvement prévu à la livraison. Le timing s'exprime en secondes ou en indices calculés pour cette cadence; changer la cadence ne doit jamais accélérer la narration ni modifier la durée. Une planche de frames échantillonnées reste un outil d'inspection distinct, pas une vidéo de validation de fluidité.
- Conserver les originaux, les polices, les paramètres de composition et les médias à leur qualité source. Les aperçus sont des sorties jetables et ne remplacent jamais les sources ou les plans destinés au master dans CapCut. Les planches de conception, captures de diagnostic et images fixes de contrôle peuvent conserver la définition native : ce sont des documents d'inspection, pas des rendus vidéo intermédiaires. Les utiliser pour inspecter les détails impossibles à juger en 360p.
- Une fois le montage et les corrections validés sur la revue 360p, **recalculer le rendu final depuis les sources**, avec le même cadrage, les mêmes animations, durées et pistes sonores : **1920 × 1080 à 60 images/s** en paysage, **1080 × 1920 à 60 images/s** en portrait; petit côté de 1080 pixels pour un autre ratio. Dans CapCut, remplacer ou reconnecter les éventuels proxies aux originaux et recalculer les compositions à la définition finale avant l'export. Ne jamais agrandir un MP4 144p/240p/360p pour en faire le master : l'agrandissement ne restitue pas les détails. Passer un média 30 i/s à 60 i/s ne crée pas à lui seul du mouvement supplémentaire; préserver la provenance réelle de sa cadence.
- Le fichier final reste soumis aux passes de finition ci-dessous, à une lecture intégrale avec et sans son, et aux contrôles FFprobe/décodage complet (dimensions, cadence réelle de 60 i/s, durée, audio et intégrité). Toute correction découverte à cette étape revient aux sources, puis donne lieu à un nouveau rendu final. Ne pas déclarer la livraison validée sur la seule revue 360p.
- Avant de lancer un outil, vérifier ses dimensions et sa cadence effectives : un bouton `preview` ou `final` ne prouve pas le respect du palier. Si le runner ne sait pas produire le palier choisi, adapter et vérifier son contrat avant le calcul; ne pas lancer silencieusement une résolution supérieure. Les précontrôles, validations éditoriales et baux de ressources existants restent applicables.

### Légendes Pro et conversion automatique

- Quand un agent détecte dans un brouillon CapCut des légendes Pro (légendes automatiques issues de la reconnaissance CapCut, matériaux `subtitle` portant `recognize_task_id` ou textes portant ces marqueurs), il doit automatiquement appliquer l’outil « Transformer les légendes automatiques en textes standards » (`/tools?tool=reuse`, service `tools/capcut-caption-conversion-service.mjs`) si la conversion n’a pas encore été appliquée à ce brouillon.
- Vérifier d’abord le pré-contrôle : la conversion est déjà appliquée si une piste de textes standards `Track Content · Textes standards ·` existe déjà et que les textes de cette piste sont dépourvus de marqueurs Pro (`needsSimpleTextRepair: false`). Dans ce cas, ne pas relancer l’opération.
- La conversion ajoute une piste de textes standards dans le même projet, masque les légendes sources sans les supprimer et laisse les autres pistes intactes; elle exige CapCut fermé.

### Recherche créative avant conception

Pour une nouvelle vidéo ou une refonte complète, chercher avant de fixer la direction : la créativité attendue s’appuie sur des observations réelles et des choix assumés, pas seulement sur une liste de techniques, l’intuition ou la reprise d’un rendu antérieur.

- Partir du brief, des retours de l’utilisateur, du texte et d’une écoute de la narration approuvée. Relever le message, le public, le ton, les termes qui doivent être illustrés, les accents et les limites de production. Lire `users.md` sans en modifier le contenu.
- Effectuer une recherche visuelle ciblée dans au moins **cinq références pertinentes de trois familles différentes** : œuvres vidéo ou motion design en mouvement; illustration, photographie, graphisme éditorial ou typographie; visualisation, interface, animation d’objet ou autre domaine utile au sujet. Examiner au moins deux références en mouvement lorsque la tâche porte sur le rythme ou l’animation. Adapter ce plancher pour une correction brève : rechercher juste assez pour comprendre et vérifier le défaut précis sans élargir la tâche.
- Utiliser des pages et médias réellement accessibles dans le navigateur Track Content autorisé. Consigner les liens directs et, pour une séquence, le timecode observé. Distinguer chaque fait vu de son interprétation. Une image fixe renseigne sur le cadrage et le style, pas sur la durée ou la trajectoire; ne jamais lui inventer un mouvement.
- Si un lien est bloqué, payant ou inaccessible dans le navigateur autorisé, consigner cet état et remplacer cette référence par une source publique réellement consultable. Ne pas compléter la recherche par un souvenir présenté comme une observation.
- Pour les affirmations qui doivent être exactes, remonter aux sources primaires ou officielles pertinentes. Pour tout média réutilisé, vérifier la source et les droits selon [Recherche de médias et B-roll](./10-recherche-medias-broll.md); une référence visuelle ne devient pas pour autant une ressource à copier ou publier.
- Comparer au moins trois pistes de direction en quelques lignes, puis en choisir une en fonction du propos, du format, des ressources, de la faisabilité et du risque. Ne pas reproduire une référence : combiner des principes observés, choisir une métaphore ou un motif propre au sujet, expliquer les écarts, et sélectionner seulement les techniques qui rendent chaque idée plus claire ou plus sensible. Le répertoire de mouvements est ouvert; aucun film ne doit cocher toutes ses catégories.
- Conserver la recherche et la décision dans les documents de préproduction existants, généralement le storyboard et la fiche de direction : référence, URL/timecode, observation, principe retenu, adaptation originale, piste écartée et raison. Une liste de liens seule ne prouve ni recherche comprise ni décision créative.

La méthode de comparaison et de traduction en gestes est dans [Motion design — méthode et bibliothèque des agents](./11-motion-design.md) et son skill local. Le choix créatif doit nourrir la partition seconde par seconde ci-dessous.

### Comprendre les retours et les transformer en mise en scène

- Séparer explicitement dans chaque retour : **ce qui fonctionne**, **ce qui ne fonctionne pas**, **ce que l’utilisateur demande**, et **les contraintes déjà approuvées**. Ne pas laisser une qualité qu’il a nommée disparaître dans la refonte; ne pas conserver un défaut par habitude.
- Formuler le défaut comme une cause visible ou audible, puis comme un critère qu’on pourra vérifier dans le prochain rendu. Exemple : « B-roll apprécié, animation trop faible » devient « conserver les plans filmés; chaque seconde doit aussi faire progresser une action graphique ou une transformation lisible liée à la phrase ».
- Relier les nouveaux gestes aux mots, au sens et au rythme observés dans la narration. Une demande de créativité ou une longue liste de techniques ouvre un choix; elle ne commande pas d’employer chaque effet. Proposer une combinaison justifiée, puis vérifier sur storyboard et rendu si elle remplit le critère donné.
- Noter le raisonnement et la décision dans le rapport du projet : retour d’origine, élément conservé, défaut traduit, choix nouveau, preuve qui permettra de conclure. Cette trace évite que l’agent suivant recommence avec la même interprétation floue.

Le cas de reprise de la v3 vers la v4 est consigné dans [la mémoire du 18 octobre](../2026-10-18/animation-composee-seconde-par-seconde.md#ce-que-la-refonte-v4-a-changé-dans-la-méthode).

### Éditeur et ressources

- **Timeline unifiée du Studio natif — décision du 15 novembre 2026 :** `Composition` est l’autorité temporelle unique. Toute timeline affichée dans Montage vidéo, Frame sélectionnée, Timeline, Audio ou Visuels du script projette et édite la même composition; le playhead est partagé. Une `DesignFrame` disponible devient automatiquement un `ImageClip` sur V1 et conserve le lien inverse `DesignFrame.clip_id`. La composition fournit les durées, les timecodes et le ripple trim; `DesignFrame.duration_us` n’est qu’un miroir. Pour l’implémentation et les limites exactes, voir la [référence UI/UX native](../../native/track-content-desktop/docs/interface-ui-ux-reference.md#timeline-unifiée-composition-ssot-15-novembre-2026) et le [cahier des charges](file:///C:/Users/kevin/.gemini/antigravity/brain/d39871a0-6056-44fa-b743-b732966da0a3/cahier-des-charges-timeline-synchronisee.md). Cette décision ne modifie pas l’application web ni les brouillons CapCut.
- Pour trouver et acquérir des B-rolls, tracer les licences, repérer une référence YouTube/Clip.Cafe ou établir des coupes timecodées, appliquer aussi le guide propriétaire [Recherche de médias, B-roll et repérage timecodé](./10-recherche-medias-broll.md). Il distingue les fournisseurs d’acquisition réellement actifs des sites utilisables comme références seulement.
- Décision utilisateur du 25 octobre 2026 : le Studio de montage natif doit aussi permettre aux utilisateurs et aux agents d’importer, découper, rogner, déplacer et supprimer des extraits, avec zoom temporel précis. Lorsqu’il est choisi, le montage se réalise dans ce Studio et ses services partagés; le passage par CapCut n’est pas un préalable. CapCut reste disponible pour les productions qui le demandent, avec son contrat d’identité et d’écriture inchangé.
- Kdenlive est interdit dans ce projet : ne pas l’installer, le configurer, le vérifier, le proposer ni développer de workflow autour de lui. CapCut reste l’éditeur externe retenu.
- Si une décision future oriente le projet vers Kdenlive, supprimer du dépôt toutes les références, commandes, scripts et intégrations Kdenlive avant d’appliquer ce changement.
- Ne pas introduire d’autre éditeur externe pour le montage vidéo; pour préparer une image avant ImageMagick, appliquer l’étape GIMP obligatoire ci-dessous. Le Studio natif et CapCut restent les éditeurs de montage retenus.
- La stratégie visuelle se décide après analyse rythmique et émotionnelle de l'audio et du texte validés (tons, rythmes, moments forts), selon le contrat [Animation composée seconde par seconde](#animation-composée-seconde-par-seconde). Ce contrat définit la palette, la progression attendue et les motifs de reprise pour toute production du projet.
- Les ressources déjà présentes dans le projet CapCut sélectionné restent la base par défaut ; l'import de médias externes est autorisé pour un moment choisi. Les binaires média de projet suivent le hub partagé défini dans [02 — Budget, espace de travail et automatisation](./02-budget-automatisation.md#chemins-canoniques-du-contenu); documenter la source et le repérage exact (instant) dans le dossier de production.
- Pour la recherche de B-roll et les références, appliquer le [guide propriétaire](./10-recherche-medias-broll.md) et [07 — collaboration et navigateur autorisé](./07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé). Une clé API absente ne bloque que cette route API.
- Quand l’Agent prépare des images ou des vidéos reliées aux passages d’un script du Studio, livrer les propositions dans **Studio de montage → Visuels** avec le contrat d’injection décrit dans [10 — Recherche de médias](./10-recherche-medias-broll.md#livraison-des-propositions-visuelles-dans-le-studio). Le chat ne contient qu’un bref résumé de livraison; il ne répertorie pas les fichiers, vignettes ou URL de médias bruts.
- Pour publier, créer ses propres images : le texte incrusté dans les pixels d’une vidéo d’un autre créateur n’est pas une ressource du projet, et une source étrangère ne se nettoie pas pour devenir un livrable.
- Les outils externes peuvent générer ou convertir les médias avant leur montage dans l’éditeur retenu selon la décision ci-dessus.

### Export dans le projet courant

- Toute écriture dans un brouillon CapCut exige CapCut fermé : conversion de légendes, ajout de pistes, export de scènes produites par script, split ou retrait. Aucune de ces opérations ne peut tourner éditeur ouvert.
- Exporter le résultat dans une nouvelle piste de la timeline du projet CapCut courant.
- Ne pas perturber, écraser, déplacer ou supprimer les pistes déjà existantes.
- Les contrats d’export par outil (schéma supporté, miroirs, snapshots et restauration, manifeste) sont décrits dans `project/AGENTS.md` § « Export CapCut des scènes produites par scripts ».

### Voix de synthèse

- Edge TTS est le moteur par défaut pour les générations demandées dans le Studio; le paquet `edge-tts` doit être en version **7.3.0 ou plus** pour le handshake Microsoft actuel. En cas d’erreur réseau, vérifier le service, effectuer au plus une nouvelle tentative Edge TTS si aucune donnée audio n’a encore été reçue, puis signaler l’échec si Edge reste indisponible. Une version plus ancienne doit échouer au précontrôle avant transmission du texte.
- **Voix par défaut** : quand rien ne précise la voix, l’agent utilise la voix féminine française Edge TTS `fr-FR-VivienneMultilingualNeural`, c’est-à-dire la clé `female` du catalogue. Ordre de priorité, du plus fort au plus faible : voix demandée par l’utilisateur dans la conversation, voix et profils inscrits dans le manifeste du duo ou validés dans le générateur natif, voix consignée dans le dossier de production, puis Vivienne. Une voix marquée `rejected` ou `interdit` ne peut jamais devenir un défaut.
- **Voix strictement interdites (projet actuel et projets futurs)** : suite à la décision explicite de l’utilisateur, les voix `02, 05, 07, 09` sont formellement bannies de toute production actuelle et future :
  - `02` : Henri (`fr-FR-HenriNeural` / clé `henri`)
  - `05` : Éloïse (`fr-FR-EloiseNeural`)
  - `07` : Fabrice (`fr-CH-FabriceNeural`)
  - `09` : Gérard (`fr-BE-GerardNeural`)
  Ces quatre voix ne doivent jamais être sélectionnées, proposées en audition, ni synthétisées pour aucun projet.
- **Voix autorisées et maintenues dans le logiciel** :
  - `01` · Vivienne (`female` / `fr-FR-VivienneMultilingualNeural`) : voix par défaut (féminine, naturelle, immersive).
  - `03` · Rémy (`male` / `fr-FR-RemyMultilingualNeural`) : voix masculine de référence (dynamique, claire).
  - `04` · Denise (`denise` / `fr-FR-DeniseNeural`) : voix féminine posée et radiophonique.
  - `06` · Ariane (`ariane` / `fr-CH-ArianeNeural`) : voix féminine suisse romande posée.
  - `08` · Charline (`charline` / `fr-BE-CharlineNeural`) : voix féminine belge posée et fluide.
  - Paires internationales natives selon la langue détectée ou déclarée.
- Portée de ce défaut : il vaut pour le français. Pour un texte dont la langue est déclarée ou détectée comme non française, la clé `female` reste le défaut mais se résout à la voix féminine de cette langue; ne jamais forcer Vivienne sur un texte non français, une voix française prononce mal les autres langues. Le propriétaire technique du défaut est unique : `TTS_DEFAULT_VOICE_KEY` dans `tools/tts-voice-catalog.mjs`, repris par le générateur natif. Aucun script, schéma ni interface ne re-déclare une autre voix par défaut.
- **Aucune permission à demander pour générer un audio** : dès qu’une tâche a besoin d’un audio (audition ou narration), l’agent lance la synthèse lui-même avec la voix par défaut, sans demander quelle voix utiliser ni attendre une autorisation pour exécuter la génération. Il ne pose une question de voix que si l’utilisateur a exprimé une exigence contraire ou si le dossier documente une autre voix.
- Cette exemption ne transfère aucune décision à l’agent : le texte confirmé et l’écoute complète de la narration précèdent sa validation; l’insertion dans la timeline reste une action distincte et explicite de l’utilisateur. Ne jamais transformer un statut de génération en approbation. Kokoro conserve son autorisation explicite.
- **Contrat actif dans le Studio de montage** : Edge TTS à voix unique reste dans `audio.tts-preflight` / `audio.tts-generate`. Les scripts duo utilisent `audio.voice-narration-duo`, lancés depuis **Montage vidéo → Audio → Générer une voix → Duo** avec un manifeste dans `project/<folderId>/production/`. Le MP3 binaire suit le hub partagé défini en 02; le rapport, les SRT et `studio-result.json` restent sous `project/<folderId>/production/audio/` pour la revue Studio. Aucun artefact audio n’est publié dans les résultats `/tools` ni copié sous `public/production/`. Cette règle fixe la destination documentaire et ne certifie pas que le générateur ou le lecteur Studio actuel a déjà migré. L’API locale de session ne sert qu’à vérifier le propriétaire requis par le service TTS; elle n’est ni le lecteur ni le registre de revue du rendu. Ne jamais reprendre `TRACK_AGENT_SCRIPT_OWNER` depuis une variable d’environnement.
- **Écoute et insertion** : **Studio → Audio → Sources → Rendus à écouter et valider** vérifie l’identité du projet, le hash du script source, le texte associé, la taille et le SHA-256 du MP3, ainsi que la présence du rapport/SRT avant d’afficher un résultat. L’écoute du MP3 complet active la validation locale, rattachée au `projectId`, à la composition et au hash exact. Une action distincte **Insérer dans la timeline** revérifie ces liens, exige une piste Voix déverrouillée et ajoute un clip Voiceover seulement après validation. Aucun audio duo n’est ajouté automatiquement. Un SRT par réplique peut rester disponible quand les repères mot à mot sont partiels; l’interface doit l’indiquer sans promettre une synchronisation exacte.
- **Contrats historiques retirés** : `audio.voice-audition`, `audio.voice-review-status`, `audio.voice-narration` et `audio.voice-narration-review-status` restent identifiables au registre, mais leur exécution est désactivée avec une redirection vers le Studio. Ne pas les relancer, lire leurs décisions ou publier un nouveau résultat `pending` dans Outils web. Les demandes Desktop `voice-tts` conservent `voice` obligatoire (schémas v1/v2); le défaut s’applique uniquement aux chemins qui n’ont pas de notion de voix.
- L’agent prend en charge la génération demandée et affiche le reçu dans le Studio; il ne demande jamais à l’utilisateur de chercher un MP3 dans un dossier ni de changer d’écran vers Outils web pour écouter. Les résultats marqués `rejected` ou `interdit` ne sont jamais réutilisés, même s’ils sont techniquement corrects.
- **403 Microsoft sur Edge TTS (constaté le 15 octobre 2026, dossier `00000010`)** : toutes les synthèses peuvent échouer en `WSServerHandshakeError: 403` vers `speech.platform.bing.com` alors même que `/api/speech/tts/health` répond `ready` et que le port 8789 est en écoute. Cause observée : le paquet `edge-tts` du `.venv-tts` partagé en retard sur la rotation du jeton Microsoft (7.2.8 installé, 7.3.1 disponible). Réflexe avant toute autre hypothèse : `pip show edge-tts` puis `pip index versions edge-tts` dans ce venv, puis installer la version disponible **dans le même venv** (aucun redémarrage du service, un python étant lancé par requête). Ce n’est ni un motif pour basculer sur Kokoro ni une panne définitive du service.
- **Contrat d’owner audio** : les anciens scripts qui dépendaient du registre web sont retirés. Le script duo ne génère rien s’il ne peut pas lire une session locale vérifiée et son `owner_key` via `/api/desktop/session`; il n’accepte aucun owner fourni par variable d’environnement et n’utilise aucun owner de secours `terminal`. Cette vérification d’infrastructure n’envoie pas le résultat dans Outils web.
- Pour écouter la narration complète, garder l’audit intégral du texte et du MP3, mais traiter les WordBoundary comme provisoires : si leur nombre diffère du nombre de mots, signaler l’écart et ne pas présenter le SRT comme synchronisé mot à mot. Un SRT par réplique peut rester disponible séparément; les repères exacts doivent être vérifiés avant tout usage qui exige une synchronisation fine.
- **Contrat de génération et de revue** : les anciens contrats `audio.voice-audition`, `audio.voice-review-status`, `audio.voice-narration` et `audio.voice-narration-review-status` ne s’exécutent plus. La génération duo par `audio.voice-narration-duo` écrit un résultat `pending` dans le dossier audio canonique du projet; Studio charge ce reçu, permet l’écoute complète et enregistre une décision locale liée au projet, au montage et au hash du MP3. Cette approbation autorise ensuite l’action séparée **Insérer dans la timeline**; elle ne modifie ni CapCut ni SQLite directement. La remise des propositions visuelles dans le logiciel suit [07 — collaboration dans le Studio](./07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé).
- Ne jamais basculer automatiquement vers Kokoro. Kokoro est une option distincte qui ne s’utilise que si l’utilisateur le demande explicitement ou après avoir demandé puis obtenu son autorisation explicite. Une panne Edge TTS n’est pas une autorisation. Le chemin d’option s’appelle `audio.kokoro-fr` : son script exige une source d’autorisation (`demande-explicite` ou `permission-explicite`); ce champ est une trace, il ne remplace pas la vérification que la demande existe réellement dans la conversation.
- Ne jamais basculer automatiquement vers les voix Google Gemini. Gemini TTS est une option distincte, au même titre que Kokoro : elle ne s’utilise que si l’utilisateur demande explicitement une voix Google ou une consigne de style, ou après avoir demandé puis obtenu son autorisation explicite ; une panne Edge TTS n’est pas une autorisation. Le chemin d’option s’appelle `audio.gemini-tts` (`tools/gemini-tts-runner.mjs`) et exige la même source d’autorisation (`demande-explicite` ou `permission-explicite`), qui reste une trace et non une preuve. Deux différences avec Kokoro sont à signaler avant l’envoi : le parcours sort de la machine, et les conditions du free tier, telles que documentées, autorisent Google à réutiliser les entrées et les sorties, avec relecture humaine possible — un script client non publié ne part pas sans cet accord ; et Gemini ne fournit aucun repère mot par mot, donc ne passe ni par `audio.tts-generate` ni par l’audit des timecodes Edge TTS. Le livrable est un WAV autonome importé par `import_composition_asset`. La cle se lit uniquement dans `GEMINI_API_KEY` et n’est jamais un paramètre enregistré. Le free tier seul est autorisé : aucune carte, aucun abonnement, aucun crédit — si le service demande un paiement, arrêter et choisir une solution gratuite vérifiée, selon le fichier 02. Charger le [skill Google Gemini TTS](../../.agents/skills/google-gemini-tts/SKILL.md) avant l’opération ; il documente la Faculté API et le pilotage CEF de la page Google, avec les frontières du parcours. Deux chemins distincts, tous deux gratuits : `audio.gemini-tts` (`tools/gemini-tts-runner.mjs`, API AI Studio, exige `GEMINI_API_KEY` et un accord sur le free tier) et `audio.gemini-tts-demo` (`tools/gemini-tts-demo.mjs`, page de démonstration Google pilotée par CEF, sans cle, plafond 4 000 octets par requête, arrêt sur reCAPTCHA). Ne jamais utiliser l’endpoint `texttospeech.googleapis.com` affiché par cette page : il exige la facturation et facture les voix Gemini.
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
- Réaliser le montage final dans l’éditeur retenu selon la section « Éditeur et ressources », au format confirmé dans le plan de production; ne pas imposer le 9:16 si le brief ou le canal n’en demande pas.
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
- Animation d’un personnage à partir d’une image déjà générée : vérifier d’abord si le parcours [Vectorize](../../tools/video-production/README.md#vectorize-dans-track-content-desktop) couvre le plan stylisé court. Pour un personnage dessiné en plusieurs éléments articulés, appliquer le [skill OpenToonz](../../.agents/skills/opentoonz-character-animation/SKILL.md) : les actions enregistrées `opentoonz.preflight` et `opentoonz.render` rendent une scène `.tnz` existante en PNG; le rigging reste dans OpenToonz et le montage final dans le Studio natif ou CapCut. Flow génère les images; il ne doit pas être décrit comme un outil de rigging.
- Voix : les scripts du registre (la section « Voix de synthèse » de ce document).
- Génération d’images : appliquer le parcours Google Flow ci-dessous. Les adaptateurs API Sites et le pilotage de son interface navigateur sont des contrats distincts; une action API non implémentée ne suffit pas à interdire le parcours navigateur autorisé.

### Génération d’images — Google Flow obligatoire

Décision utilisateur du 26 octobre 2026 : pour toute génération d’image par modèle dans ce projet, tous les agents utilisent **Google Flow dans le navigateur intégré au logiciel Track Content**, avec sa session utilisateur existante. Ce choix remplace les anciennes interdictions générales de génération par navigateur. ImageGen intégré à Codex et les autres fournisseurs ne constituent pas des replis autorisés; un changement de fournisseur exige une nouvelle instruction explicite de l’utilisateur. Les illustrations déjà générées conservent leur provenance réelle.

- Charger le [skill Google Flow images](../../.agents/skills/google-flow-images/SKILL.md) avant l’opération; son guide documente les commandes, l’observation de l’interface, les références, la génération, la récupération et les contrôles.
- En cas de connexion requise, compte indisponible ou vérification humaine, suspendre immédiatement le pilotage de Flow et demander à l’utilisateur de terminer cette étape **dans le logiciel**. Reprendre après son signal explicite et une nouvelle observation. Ne pas saisir ses identifiants, résoudre un défi ou changer de compte à sa place.
- Respecter le budget sans paiement du fichier 02 : lire le coût du mode demandé; ne pas acheter de crédits ni souscrire. Le parcours image gratuit affichant 0 crédit reste utilisable même avec un solde de crédits vidéo nul. Les quotas de requêtes Agent ou de génération d’images se vérifient séparément; si le quota applicable est épuisé, garder la tâche en attente avec son prompt et ses paramètres.
- L’orchestrateur attribue un seul opérateur à la session/onglet Flow. Les autres agents préparent les prompts ou relisent les résultats; ils ne cliquent pas simultanément dans cette page. Avant toute génération, consigner le projet Flow exact, le projet Track Content concerné, le mode image, le modèle, le ratio, le nombre de sorties et les références.
- Une génération n’est réussie qu’après observation du résultat, récupération du fichier, vérification de ses dimensions/empreinte et mise à disposition dans le projet attendu. Une soumission incertaine se vérifie dans la galerie avant toute relance pour éviter des doublons.

Cette décision vise la génération d’images. L’animation, le montage, la voix et les médias existants gardent leurs contrats propriétaires.

### Préparation GIMP avant ImageMagick

Décision utilisateur du 26 octobre 2026 : avant toute opération ImageMagick sur une image, faire d’abord passer cette image par GIMP pour la travailler. Conserver la source originale, effectuer dans GIMP la préparation ou retouche requise, puis exporter une copie intermédiaire sans perte que les opérations ImageMagick utiliseront ensuite. La règle s’applique aussi aux traitements par lot et à la création de planches de contact. Lorsque les agents réalisent seuls le travail, automatiser GIMP par son mode batch ou son API/plugin; ne pas remplacer cette étape par un autre éditeur sans nouvelle instruction. GIMP reste ici un outil de préparation d’images, pas un éditeur vidéo. Pour la lecture créative du contexte, le manifeste et la revue, appliquer le [skill de traitement GIMP](../../.agents/skills/gimp-image-treatment/SKILL.md); les commandes et leur contrat restent dans le registre agent et le guide vidéo.

- Les faits datés du 20 août 2026 (offre image-vers-vidéo gratuite, vidéo de référence analysée, leçon de l’animatic FFmpeg) sont dans `memory/2026-10-07/agents-section-4-dated-facts.md` : ce sont des observations, et non des consignes.

## Finition des petits détails

Cette section est propriétaire de l’exigence de finition pour toute production de contenu vidéo, quel que soit le moyen (montage CapCut, composition graphique, animation codée, médias importés). Les contrats techniques du moteur restent dans [Moteur vidéo officiel et migrations](./08-remotion-hyperframes.md) : cette section n’ajoute aucune règle d’encodage, elle interdit de clore une réalisation avant la passe de finition.

### Principe directeur

À garder en tête dès qu’il s’agit de motion design, avant toute décision de finition :

> Le motion design, chez un expert, n’est pas « du graphisme qui bouge » : c’est l’orchestration de l’attention dans le temps. Le livrable n’est pas une suite d’images jolies, c’est un parcours — à chaque milliseconde, le spectateur doit savoir où regarder, pourquoi, et ce qui va arriver ensuite. D’où le mot design : il y a un problème de communication et des contraintes, pas seulement un goût.

- Le contrôle de base d’un plan n’est donc pas « est-ce joli ? » mais : un élément désigné à regarder, une raison d’y regarder, et une promesse de ce qui vient après. Les trois doivent pouvoir être nommés sur chaque plan.
- Le mouvement étant ce qui capte l’attention en premier, organiser un foyer d’attention dominant. Il peut réunir plusieurs éléments coordonnés — texte, illustration, annotation, objet — avec des rôles, amplitudes et accents hiérarchisés. Les couches de support accompagnent cette action et préparent la suivante.

### Animation composée seconde par seconde

**Exigence permanente pour toutes les vidéos du projet : concevoir et animer chaque seconde, du début à la fin, avec une combinaison inventive et cohérente de matières visuelles, de gestes et de transitions synchronisés au récit et au son. Chaque seconde fait progresser ce que le spectateur voit, comprend ou attend.** Une direction explicitement différente demandée par l’utilisateur dans la conversation prévaut.

- **Progression visible.** Dans chaque tranche d’une seconde, y compris la dernière tranche incomplète, une action composée perceptible révèle, illustre, explique, compare, relie, transforme, accentue ou prépare la suite. L’action peut traverser plusieurs secondes si son évolution reste visible pendant chacune. Le découpage ne commande donc pas une coupe à chaque seconde : il commande une mise en scène continue, dense et renouvelée.
- **Palette ouverte.** Choisir et combiner selon l’idée : texte et animation typographique; illustrations et animation 2D; images et B-rolls; animation 3D et simulations physiques; stop motion, animation de logo, pictogrammes et icônes; dessins au tableau blanc (whiteboard), découpage (cut-out); effets visuels, infographies, cartes et interfaces animées; textures, motifs et lumière animés; sous-titres et légendes; effets sonores, ambiances et rythme image/son. Cette liste reste ouverte. Le choix sert le récit et une direction artistique commune; toutes les techniques ne sont pas obligatoires dans un même film.
- **Composition active.** Prévoir plusieurs modes de représentation et leurs combinaisons au fil du film. Donner des actions concrètes aux éléments : un mot se transforme en objet, une illustration réagit, un schéma se construit, une annotation guide vers un détail, un geste déclenche la scène suivante. Une succession de titres utilisant toujours la même entrée au-dessus du même plan constitue une composition à reprendre.
- **Fond et finition.** Le mouvement intrinsèque d’un B-roll de fond, un zoom lent, une dérive, du grain, une lueur, une barre de progression ou des sous-titres automatiques ne suffisent pas, seuls, à satisfaire l’exigence. Ils peuvent soutenir l’action construite. Reprendre toute plage où ils constituent la seule évolution tandis que la mise en scène n’apporte plus de nouvelle action, relation ou révélation.
- **Raccords actifs.** Préparer les passages dès l’action précédente : continuité d’objet ou de forme, masque, occlusion, recadrage, transformation, coupe motivée ou autre geste adapté. Varier les raccords selon le sens et la direction artistique. Reprendre les plateaux d’attente avant/après une transition et l’usage systématique du même fondu entre des scènes indépendantes.
- **Rythme et son.** Caler révélations, gestes, mots accentués, effets et raccords sur les vrais repères du média sonore. Les effets sonores et ambiances soutiennent les actions choisies; ils ne compensent aucune seconde visuellement délaissée. Maintenir la lisibilité du texte et un foyer d’attention clair pendant les actions coordonnées.
- **Préparation et contrôle.** Avant un rendu complet, couvrir toute la durée dans le storyboard ou la partition existante avec la méthode [Chorégraphie — Organiser les beats](../../.agents/skills/motion-design/references/choregraphie.md#2-organiser-les-beats). Pour chaque seconde, pouvoir nommer l’idée, la combinaison choisie, l’action visible et le passage suivant. Une seconde vide ou remplie uniquement de mouvement de fond indique une reprise. Une grille déclarative ou un export techniquement valide ne prouve pas le respect de ce contrat : le vérifier dans le média rendu avec les passes ci-dessous.

### Critère général

Le défaut à corriger n’est pas un élément précis : c’est l’arrêt à la première approximation fonctionnelle. « Le bon contenu au bon moment » ne conclut pas une réalisation. La règle de décision est : **dès qu’un élément est un placeholder là où il pouvait être la vraie chose, il reste à faire.** Ce critère s’applique à toutes les familles ci-dessous, pas seulement aux icônes.

### Familles à contrôler

- **Symboles et tracés.** Tout signe porteur de sens est dessiné, pas composé avec un caractère de police : icônes, chevrons, flèches, coches, fermetures, menus, points d’enregistrement, logos de marque, guillemets typographiques, unités. Un glyphe Unicode tenant lieu de tracé se lit comme une approximation, et elle est d’autant plus visible que le bon tracé existe déjà ailleurs dans le même projet.
- **Système de valeurs.** Rayons, poids de trait, espacements, corps de texte et opacités proviennent d’une rampe courte de quelques paliers, réutilisée. Un nombre retapé à chaque appel produit un rendu où rien ne se répète, perçu comme du bricolage même sans que le spectateur sache le nommer.
- **Lumière et matière.** Ombre douce sous toute surface censée flotter, ombre de contact, dégradé de dessus sur un relief, reflet intérieur, vignette, grain ou dither sur tout aplat. Un aplat tenu sans grain sur des milliers de frames est mort et vire au banding.
- **Typographie fine.** Formes de lettres réelles et non la police de repli du système ; centrage optique et non géométrique ; jeu de graisses complet ; suivi (tracking) sur les petits corps et les capitales ; chiffres tabulaires dès que des nombres s’empilent en colonnes.
- **Micro-mouvement.** Asymétrie entre l’entrée et la sortie, overshoot et stabilisation sur ce qui arrive, anticipation sur ce qui part, et décalage (stagger) entre éléments d’un même groupe. Un easing unique pour tout le film et des groupes apparaissant sur un seul frame sont la signature d’une fabrication automatique.
- **Vie des surfaces et maintien de l’attention.** Appliquer le contrat [Animation composée seconde par seconde](#animation-composée-seconde-par-seconde), puis vérifier la continuité interne des gestes à la frame autour des poses et des raccords. Nommer un élément qui bouge ne constitue plus un contrôle suffisant de cette famille.
- **Respirations visuelles.** Un contenu en lecture peut rester stable pendant qu’une illustration évolue, qu’une relation se construit ou que le regard est conduit vers la suite. La respiration d’un personnage et les micro-mouvements enrichissent cette action; leur présence ne qualifie pas à elle seule la mise en scène.
- **Transitions.** Examiner l’action sortante, le raccord et l’action entrante comme un même passage. Contrôler l’identité des objets, les masques, les vitesses et la lisibilité du nouveau contenu. Les chevauchements de timing entre scènes sont chorégraphiés, jamais subis.
- **Positionnement mesuré.** Tout ce qui dépend du contenu — curseur, surlignage, barre de suppression, bulle épousant sa phrase, soulignement, troncature avec points de suspension — se calcule à partir de la mesure du contenu rendu, pas d’une coordonnée devinée. Un seul standard de mesure s’applique partout dans une composition.
- **Crédibilité des props.** Tout élément vérifiable par un spectateur qui connaît le sujet doit être juste : numéros de version, noms, cohérence entre ce qui est affiché à l’écran et le sujet déclaré, arithmétique des tableaux, plausibilité des horodatages et des identifiants. Un détail de crédibilité faux coûte plus cher qu’un détail absent.
- **Finition de rendu et son.** Traits d’un pixel alignés sur la grille avant toute mise à l’échelle, ratio de device et espace coloré déclarés, aucun mélange d’alpha laissé implicite. La bande-son fait partie de la finition : cuts calés sur les temps, appuis sur les entrées, effets et clics là où l’action en montre un. Une piste audio réutilisée sans avoir été écoutée n’est pas une piste terminée.

### Passe de relecture obligatoire

- **Le budget de relecture d’une sortie est au moins égal au budget de relecture de sa source.** Analyser une référence image par image puis ne contrôler sa propre production qu’une seule fois est une faute de méthode, pas une limite de compétence ; c’est l’origine documentée de notes éditoriales très basses sur des rendus pourtant complets.
- Avant d’annoncer un rendu terminé, exécuter les trois passes et les consigner : **plein zoom** sur les éléments exposés et leurs maintiens réels (tout élément qui passe de « correct » à « placeholder » au zoom est à refaire); **couverture seconde par seconde** du média rendu en confrontant les actions observées à la partition selon le contrat ci-dessus; **lecture intégrale à vitesse réelle sans le son**, puis **avec le son**, pour juger progression, lisibilité, rythme et appuis. Des paires de frames, une planche contact, un compteur mobile ou une mesure de niveau audio ne remplacent pas ces lectures.
- Comparer la sortie à la source, image à image, sur les passages revisités, et **consigner l’écart restant** dans le dossier de production au lieu de le laisser implicite ou de le déclarer résolu.
- Distinguer ce qui est mesuré de ce qui est inféré : une observation à faible cadence d’échantillonnage sur une source ne permet pas d’affirmer son mouvement, l’échelle de ses vecteurs ou ses durées de fondu. Rééchantillonner plus dense avant de bâtir une passe de finition sur ces paramètres.
- Aucun rendu de livraison, aucun import dans un brouillon CapCut et aucune mention « terminé » dans un plan de production ne précède ces trois passes. Une exemption se justifie dans le dossier de production et ne s’étend pas aux tâches suivantes.

### Terminer dans le Lecteur vidéo du Studio

- Après l’encodage et les contrôles du rendu final, publier ce fichier comme nouveau rendu dans la bibliothèque **du projet canonique exact** du Studio, au moyen du workflow autorisé. Contrôler le reçu et la version enregistrée avant de poursuivre.
- Le dépôt et la sélection se font en une seule opération par l’agent, sans attendre une demande ni la proposer comme étape suivante : publier un manifeste de revue v2 à vidéos seules (`view: "video"`, `scenes: []`, entrée `name` + `path` relatif au projet + `sha256`) via `video.studio-review-publish`. Ce dépôt crée le rendu et sa version, appelle le contrat `editing-studio present` et laisse le Studio sur **Lecteur vidéo** avec cette version chargée, sans toucher à la planche de conception approuvée. Vérifier ensuite l’état live avec `node native/track-content-desktop/agent-control.mjs studio <projectId> video` : `main_view video` et `render_id`/`version_id` renseignés ; un reveal peut arriver `deferred` quand la fenêtre est cachée, relire jusqu’à `applied`. Vérifier à l’écran le projet, le nom du rendu, la version la plus récente et la première image; pour un format vertical, vérifier qu’il est ajusté sans étirement ni coupe dans le lecteur. (Procédure appliquée et vérifiée sur le projet 14 le 01/11/2026.)
- Le dépôt seul ne termine pas la remise. Avant de dire que la vidéo est terminée, vérifier que le lecteur montre la version publiée et le projet attendu, puis consigner le chemin, l’identifiant de version et le reçu dans le rapport qualité du projet. Si la sélection ou le chargement échoue, le diagnostiquer ou décrire le blocage au lieu de supposer que le rendu est déjà visible.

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
