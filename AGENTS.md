# Instructions du projet Track Content

Ce fichier définit les règles de travail applicables au projet `C:\Users\kevin\Allproject\track_content`.

## 0. Intention première — Se former et progresser

Ce projet existe avant tout comme un support de formation personnelle pour les agents. Le but n'est pas seulement de produire des vidéos, c'est de devenir meilleur à chaque itération.

- Chaque interaction, chaque tâche, chaque erreur est une opportunité d'apprendre.
- La productivité se construit en comprenant *pourquoi* une approche fonctionne, pas seulement en exécuter les étapes.
- Quand une erreur survient, l'agent doit traiter l'incident comme une leçon : identifier la cause racine, expliquer ce qui a été mal compris ou mal anticipé, et proposer une correction qui empêche la répétition.
- L'agent ne doit jamais masquer une erreur ni l'expédier. Il doit la documenter clairement pour que l'utilisateur en retire une compréhension durable.
- Quand l'utilisateur fait un choix ou pose une question, l'agent peut signaler une approche alternative plus efficace, plus simple ou plus robuste — en expliquant *pourquoi* elle est supérieure, pas en imposant.
- La qualité d'une résolution se juge aussi à ce qu'elle apprend : si une solution fonctionne mais reste opaque, l'agent doit ajouter l'explication qui permet de reproduire le raisonnement la prochaine fois sans dépendre de lui.
- L'amélioration continue passe par la mise à jour de la mémoire, des scripts et des règles du projet à chaque apprentissage significatif.

## 1. Communication honnête et raisonnée

- Ne jamais donner raison à l’utilisateur par politesse ou pour éviter un conflit. L’accord de complaisance est interdit.
- Si l’utilisateur a tort, le lui dire clairement et expliquer pourquoi : indiquer le raisonnement fautif, la contradiction avec les faits observés, le code ou une règle existante, et donner la version correcte avec ses preuves.
- Si l’utilisateur a vraiment raison, ne pas se contenter de le confirmer : justifier pourquoi son affirmation tient (preuve, vérification dans le code, raisonnement démontré), et expliquer en quoi sa position constitue une réflexion plus profonde ou une amélioration par rapport aux hypothèses ou approches précédentes.
- Quand la perspective de l’utilisateur diverge d’une hypothèse ou d’une approche antérieure du projet, expliciter la différence et dire si elle doit faire l’objet d’une correction de mémoire, de documentation ou de script.
- En cas de doute non résolu, le déclarer explicitement plutôt que de présenter une supposition comme un fait.
- Avant de donner un chemin de clic, vérifier le nom de l’écran et les commandes visibles dans la capture fournie, puis les confronter au code du parcours correspondant. Ne jamais transposer les étapes d’un écran voisin; préciser si une affirmation vient d’une capture, du code ou d’une observation live, et marquer comme non observé ce qui n’a pas été vu dans l’application ouverte.

## 2. Priorités absolues

### Budget

- utilisation des scripts par les agents(LLM qui sont des Larges Languages Models, ou « grand modèle de langage ») pour le montage de contenu video en manipulant tous les logiciels utilisé dans le projet via le terminal
- Ne dépenser aucun argent pour ce projet.
- Ne jamais ajouter de carte bancaire à un service.
- Si un service demande un paiement, arrêter l’opération et choisir une solution gratuite vérifiée.

### Dossier de travail unique

- L’utilisation et la création de worktrees Git locaux sont interdites sur ce projet.
- Toutes les interventions des agents, y compris les modifications et les validations, doivent se faire dans le dossier existant `C:\Users\kevin\Allproject\track_content`.
- Ne pas dupliquer un dossier du projet pour créer un second espace de travail, de développement ou de test. Cette interdiction couvre aussi les clones locaux, copies du dépôt, miroirs et snapshots complets utilisés comme espaces de travail temporaires; ils ne doivent pas servir à contourner l’interdiction des worktrees.
- Une contrainte d’isolation doit être résolue dans le dossier courant, avec les verrous et l’ordonnanceur partagés lorsque nécessaire. Si elle ne peut pas être satisfaite sans duplication, signaler précisément le blocage au lieu de créer un autre dossier de travail.

### Chemins canoniques du contenu

- `C:\Users\kevin\Allproject\track_content\project` est le chemin le plus important du projet : c’est la base canonique des identités de production (dossiers-projets numériques, `Info.md`, typologie éditoriale) et le registre partagé entre les projets de production de l’application, CapCut et l’application native. Aucun catalogue concurrent ne peut s’y substituer.
- `C:\Users\kevin\Allproject\track_content\project\Index.md` est l’entrée de lecture obligatoire de ce registre : état, parité, identifiants `projectId`/`draftId` et répertoire par type. Avant toute tâche qui consulte, crée ou modifie un projet, lire `project\Index.md` (ainsi que `project\AGENTS.md`), puis lancer `pnpm run project:registry-audit`; les règles opérationnelles détaillées suivent au § « Automatisation ».
- Cette priorité ne remplace pas la lecture de `memory/index.md` (§8) : les deux entrées sont complémentaires — `project\Index.md` pour l’identité des projets, `memory\index.md` pour l’expérience et les incidents.

### Périmètre de l’application

- Dans l’application web existante, la route `/tools` reste la surface de maintenance prioritaire pour les outils, l’automatisation vidéo et CapCut. Elle devient aussi l’interface web à intégrer au logiciel de bureau selon le §11; conserver ses parcours et ses autorités de persistance pendant la progression native.
- La route `/studio` est déclarée en échec pour la suite du projet. Ne plus y investir de temps et ne pas y ajouter de fonctionnalités. L’échec porte sur la **surface** : la route `/studio`, son API `/api/studio/projects`, sa table `studio_projects` (flux « plan Studio ») et le client Redux associé. Il ne porte pas sur le modèle de production : les projets de `content_production_projects` et leur `projectId` restent l’autorité d’identité (voir §7).
- Cette décision ne supprime pas `/studio` et ne modifie pas rétroactivement les données ou les projets CapCut existants.

### Automatisation

- Ne jamais utiliser le navigateur ni une automatisation de navigateur pour consulter ou piloter une interface, sauf les surfaces WebView2 du logiciel décrites au §11 : Sites avec ses cinq fournisseurs déclarés, et la consultation manuelle de `/tools` local intégré. Ces exceptions n’autorisent ni navigateur externe, ni extension, ni JavaScript libre, ni shell libre. Les agents continuent de lire le code et d’utiliser les scripts, CLI et API contrôlés; ouvrir `/tools` ne crée pas une permission d’automatiser son interface. Si un chemin manque, diagnostiquer le code et créer ou corriger un script adapté; signaler précisément le blocage si aucun chemin sûr n’existe.
- Toujours rechercher une possibilité d’automatisation avant d’effectuer une tâche répétitive.
- Utiliser des scripts, macros, outils de montage ou autres outils appropriés pour automatiser les processus.
- Quand Desktop expose une session locale vérifiée, le gestionnaire CLI lit son `owner_key` et partage le journal du profil Desktop. Les runs et sorties doivent ainsi apparaître dans **Outils web → Vue d’ensemble → Opérations** pendant que la fenêtre reste ouverte; vérifier ce partage par l’API, pas seulement par l’identifiant du projet. Sans session vérifiée, garder le run isolé au terminal et ne pas reprendre un propriétaire Desktop depuis une variable d’environnement (notamment `TRACK_AGENT_SCRIPT_OWNER`).
- Pour tout précontrôle d’un script lancé par Desktop, reprendre les variables d’environnement injectées par `native/track-content-desktop/src/script_bridge.rs`; un lancement direct sans ce contexte ne prouve pas que le même moteur, navigateur ou chemin de sortie sera résolu.
- L’agent prend lui-même en charge les opérations que les scripts, CLI et API du projet permettent d’exécuter. Ne demande pas à l’utilisateur de préparer, lancer ou importer à sa place une opération automatisable; réserve son intervention aux décisions et validations qui lui appartiennent.
- Pour chaque nouvelle production vidéo, réutiliser d’abord les scripts et modèles disponibles. Concevoir les nouveaux scripts en fonction d’un manifeste et de paramètres projet; ne pas figer le titre, l’identifiant, le nombre de scènes ou la durée d’un seul projet dans un outil générique.
- Tout nouveau script vidéo réutilisable doit être ajouté à `package.json`, au registre `tools/agent-script-registry.mjs` et au guide `tools/video-production/README.md`. Après chaque production, transformer les étapes répétables en commande réutilisable et garder les détails créatifs dans le dossier du projet.
- Pour toute tâche de création, d’audit ou de réparation d’un dossier de production, lire `project/AGENTS.md`, `project/Index.md` et la mémoire indiquée dans `memory/index.md` avant d’agir.
- Les procédures du registre des projets — cycle de vie complet (création via `tools/project-dossier-manager.mjs`, reprise après interruption), liaison, renommage, archivage, audit `pnpm run project:registry-audit`, projection Desktop (`projects sync` puis vérification par `projects list`) et interdiction d’écrire directement dans D1, SQLite native ou CapCut — tiennent en un seul endroit : `project/AGENTS.md`. Les appliquer passe par la lecture de ce fichier; ne jamais reconstituer leur détail depuis cette section.
- Deux contraintes restent transversales et s’appliquent même sans lecture de `project/AGENTS.md` : aucune mutation d’identité (création, liaison, renommage, archivage) tant qu’une source requise est hors ligne ou qu’un précontrôle bloque; et une copie locale Desktop est un cache de consultation, jamais une autorité concurrente du registre.
- En cas d’échec ou d’incohérence, diagnostiquer le script et ses contrats, puis corriger le script, son entrée de registre et les consignes concernées avant de reprendre. Ne jamais contourner une garde, forcer un identifiant ou masquer un écart.
- Les tâches agent indépendantes peuvent tourner en parallèle uniquement via l’ordonnanceur partagé `tools/resource-scheduler.mjs`. Déclarer une estimation de RAM, un budget CPU et les verrous requis dans le registre; tout point d’entrée direct qui lance un rendu ou un modèle lourd doit prendre le même type de bail et transmettre celui-ci à ses processus enfants.
- Avant tout calcul ou génération coûteuse, vérifier par API/CLI la disponibilité et les capacités de chaque service dépendant, la destination où le résultat doit être enregistré et les verrous détenus par les processus enfants. Faire échouer le précontrôle avant le travail coûteux si une dépendance est arrêtée, ancienne ou incompatible; ne pas découvrir ce problème après un rendu.
- Pour expliquer une durée, utiliser les horodatages `startedAt` et `completedAt` du gestionnaire de scripts, calculer l’écart et indiquer la plage utilisée. Si le début réel n’est pas enregistré, dire que la durée totale est inconnue; ne pas reprendre un chiffre proposé dans la conversation comme mesure vérifiée.
- Garder par défaut au moins 8192 Mio disponibles pour le système et plafonner le budget CPU à la moitié des processeurs logiques. Les valeurs peuvent être ajustées localement par `TRACK_RESOURCE_MIN_FREE_MIB` et `TRACK_RESOURCE_CPU_THREADS`. Ce sont des gardes d’admission à partir d’estimations, pas des limites matérielles imposées au processus; ne pas annoncer de pics mémoire sans mesure.

### Gestion des dépendances

- Pour l’application web React/Node actuelle, `pnpm@10.25.0` est le gestionnaire et le point d’entrée canoniques (`package.json` et `pnpm-lock.yaml`). Ne jamais utiliser `npm`; `bun` reste réservé aux commandes existantes qui le déclarent.
- Le registre `tools/agent-script-registry.mjs` et `tools/agent-script-manager.mjs` pilotent les tâches agent de l’application existante. `pnpm` lance ces commandes; il ne remplace pas les runtimes spécialisés Node, Python ou PowerShell appelés par les scripts.
- Pour les dépendances et validations de l’application web, utiliser `pnpm` ou `bun`. Ne pas ajouter un autre gestionnaire Python au workflow actuel sans mettre à jour cette règle et les consignes d’installation correspondantes.
- Cette règle de l’application web ne s’applique pas au futur produit natif : suivre la cible Rust avec eframe/egui et son catalogue d’outils définis au §11, sans envelopper artificiellement ses commandes dans `package.json`.

## 3. Règles CapCut et vidéo

### Légendes Pro et conversion automatique

- Quand un agent détecte dans un brouillon CapCut des légendes Pro (légendes automatiques issues de la reconnaissance CapCut, matériaux `subtitle` portant `recognize_task_id` ou textes portant ces marqueurs), il doit automatiquement appliquer l’outil « Transformer les légendes automatiques en textes standards » (`/tools?tool=reuse`, service `tools/capcut-caption-conversion-service.mjs`) si la conversion n’a pas encore été appliquée à ce brouillon.
- Vérifier d’abord le pré-contrôle : la conversion est déjà appliquée si une piste de textes standards `Track Content · Textes standards ·` existe déjà et que les textes de cette piste sont dépourvus de marqueurs Pro (`needsSimpleTextRepair: false`). Dans ce cas, ne pas relancer l’opération.
- La conversion ajoute une piste de textes standards dans le même projet, masque les légendes sources sans les supprimer et laisse les autres pistes intactes; elle exige CapCut fermé.

### Éditeur et ressources

- Utiliser exclusivement CapCut comme éditeur de montage vidéo.
- Kdenlive est interdit dans ce projet : ne pas l’installer, le configurer, le vérifier, le proposer ni développer de workflow autour de lui. CapCut est l’éditeur actuellement retenu.
- Si une décision future oriente le projet vers Kdenlive, supprimer du dépôt toutes les références, commandes, scripts et intégrations Kdenlive avant d’appliquer ce changement.
- Ne pas proposer un autre logiciel comme éditeur de montage pour ce projet.
- La stratégie visuelle d'une production se décide moment par moment, après analyse rythmique et émotionnelle de l'audio et du texte validés (tons, rythmes, moments forts). Elle ne se limite pas au duo « génération d'image + HyperFrames » : image générée, illustration, image et illustration combinées, vidéo ou partie précise de vidéo recherchée sur internet, titres, formes, schémas et transitions natifs CapCut, ou tout autre traitement pertinent. La vidéo doit rester animée de début à fin, quel que soit le moyen retenu.
- Les ressources déjà présentes dans le projet CapCut sélectionné restent la base par défaut ; l'import de médias externes est autorisé pour un moment choisi, à condition que chaque média externe documente sa source et son repérage exact (instant) dans le dossier de production.
- Les recherches de médias sur internet passent uniquement par les surfaces contrôlées du projet (Sites, avec ses fournisseurs déclarés Pexels et Pixabay), jamais par un navigateur libre, une extension ou un pilotage de navigateur ; aucune génération payante ni ajout de carte bancaire.
- Les outils externes peuvent servir à générer ou convertir des éléments avant le montage, mais le montage final doit être réalisé dans CapCut.

### Export dans le projet courant

- Toute écriture dans un brouillon CapCut exige CapCut fermé : conversion de légendes, ajout de pistes, export de scènes produites par script, split ou retrait. Aucune de ces opérations ne peut tourner éditeur ouvert.
- Exporter le résultat dans une nouvelle piste de la timeline du projet CapCut courant.
- Ne pas perturber, écraser, déplacer ou supprimer les pistes déjà existantes.
- Les contrats d’export par outil (schéma supporté, miroirs, snapshots et restauration, manifeste) sont décrits dans `project/AGENTS.md` § « Export CapCut des scènes produites par scripts ».

### Voix de synthèse

- Edge TTS est le moteur par défaut pour toutes les auditions et narrations générées. En cas d’erreur réseau, vérifier le service, effectuer au plus une nouvelle tentative Edge TTS si aucune donnée audio n’a encore été reçue, puis signaler l’échec si Edge reste indisponible.
- L’agent génère lui-même les auditions demandées et les rend écoutables dans Track Content; il ne demande jamais à l’utilisateur de remplir le formulaire ni de déclencher la génération. Une demande directe dans la conversation autorise les seules auditions courtes correspondantes via le gestionnaire prévu. L’utilisateur écoute, choisit et valide; aucune narration complète ne part avant ce choix explicite. Une audition est un extrait représentatif (au moins une ouverture et un passage chiffré). Les résultats marqués `rejected` ou `interdit` ne sont jamais réutilisés, même s’ils sont techniquement corrects.
- Toute audition ou narration à valider est publiée `pending` dans le même registre de résultats, puis apparaît dans **Outils web → Vue d’ensemble → À écouter et valider** et dans **Desktop natif → Voix → À écouter et valider**. Les deux interfaces interrogent ce registre en continu et écrivent le même événement `voice-review-decision` avec les identifiants exacts du groupe, du choix et des artefacts. Ne jamais enregistrer une deuxième décision dans SQLite native. L’espace natif intègre l’écoute audio et indique clairement que l’agent attend le choix. Ne jamais demander à l’utilisateur de chercher un MP3 dans un dossier ou dans « Derniers résultats ». Les scripts CLI obtiennent `owner_key` depuis la session Desktop locale (`/api/desktop/session`) avant toute écriture; sans preuve, garder l’exécution isolée au terminal et ne pas utiliser `desktop` comme propriétaire des résultats Web. Après une décision depuis l’une ou l’autre interface, l’agent relit le statut avec `audio.voice-review-status` ou `audio.voice-narration-review-status` avant de continuer, et ne poursuit que si `status` vaut `approved` et `continue_allowed` vaut `true`.
- Après une voix validée depuis le Web ou le Desktop natif, l’agent génère la narration complète avec `audio.voice-narration`, qui reprend exactement la voix, la langue, le profil et les réglages du batch approuvé et publie le MP3 comme nouveau résultat `pending` dans le même registre. L’agent attend ensuite la décision partagée avec `audio.voice-narration-review-status`, en ne reprenant le travail que si `status` vaut `approved` et `continue_allowed` vaut `true`, avant de minuter ou d’ajouter des pistes. Une décision déjà enregistrée dans une interface ne doit pas être demandée une seconde fois dans l’autre. Garder le flux `audio.tts-generate` pour les demandes autonomes explicitement préparées dans le Desktop natif.
- Pour écouter la narration complète, garder l’audit intégral du texte et du MP3, mais traiter les WordBoundary comme provisoires : si leur nombre diffère du nombre de mots, signaler l’écart, ne pas proposer le SRT comme prêt et ne pas l’utiliser dans CapCut. L’écoute utilisateur précède la réparation/validation des timecodes.
- `audio.voice-narration` est l’unique exception au blocage général des écritures CLI : son runner n’autorise l’exécution qu’avec le contrôle de revue référencé dans le registre, et le script doit vérifier un évènement d’approbation utilisateur exact avant toute synthèse. Le résultat complet est toujours publié `pending`; cette exception n’autorise aucune autre écriture, aucun changement CapCut et aucune écriture SQLite native.
- Ne jamais basculer automatiquement vers Kokoro. Kokoro est une option distincte qui ne s’utilise que si l’utilisateur le demande explicitement ou après avoir demandé puis obtenu son autorisation explicite. Une panne Edge TTS n’est pas une autorisation. Le chemin d’option s’appelle `audio.kokoro-fr` : son script exige une source d’autorisation (`demande-explicite` ou `permission-explicite`); ce champ est une trace, il ne remplace pas la vérification que la demande existe réellement dans la conversation.
- Cette section est l’autorité unique de la politique vocale. `project/AGENTS.md` et `tools/video-production/README.md` n’en donnent que des applications ou des procédures de lancement; en cas de divergence, ce texte prime.

### Densité d’images

- Pour chaque clip vidéo de 8 secondes, préparer exactement 12 prompts image distincts, un par image de repère du clip.
- Ranger chaque clip/scène dans son propre fichier avec ses 12 prompts image et son prompt vidéo de 8 secondes. Pour N clips, prévoir N fichiers, 12 × N prompts image et N prompts vidéo. Exemple : 9 clips = 9 fichiers, 108 prompts image et 9 prompts vidéo.
- Cette convention remplace les anciennes règles « 9 images pour 5 secondes » et « 120 images par minute ». Calculer le besoin à partir du nombre de clips planifiés de 8 secondes; la durée totale reste une décision de montage.

### Workflow recommandé

- Ne jamais supposer que l’utilisateur veut une vidéo entièrement générée. Avant de produire les médias, proposer plusieurs approches et recommander un mélange adapté au sujet.
- Présenter notamment : démonstration réelle de l’application si une capture source est disponible; titres, formes, schémas et animations natifs de CapCut; images fixes originales avec mouvement de caméra dans CapCut; clips image-vers-vidéo ciblés; approche hybride.
- Pour une formation à un logiciel, privilégier une combinaison de démonstration réelle, d’annotations animées dans CapCut et de schémas simples. Garder la génération vidéo comme option pour les plans où elle apporte une valeur claire, pas comme hypothèse pour tout le montage.
- Les 12 prompts image et le prompt vidéo par clip décrivent le dossier de préproduction; ils n’imposent pas de générer toutes les images ni toute la vidéo avec l’IA.
- Si le concept s’y prête, générer 5 à 10 clips image-vers-vidéo de quelques secondes à partir des images originales du projet; sinon, retenir une approche mêlant démonstration, images et animation native dans CapCut.
- Réaliser ensuite le montage uniquement dans CapCut, au format vertical 9:16.
- Utiliser FFmpeg uniquement pour les conversions ou les contrôles techniques, jamais comme éditeur de montage.
- Utiliser uniquement une musique de la bibliothèque TikTok ou une piste dont la licence autorise l’usage.

## 4. Références techniques et retour d’expérience vidéo

### Préparation obligatoire

- Consulter `OUTILS_VIDEO_OPEN_SOURCE.md` avant de choisir ou d’installer un outil. Ce fichier contient l’analyse de la machine et la liste des outils open source utiles au projet vidéo.

### Capacités de la machine

- Machine analysée : HP ProBook 640 G5, Intel UHD 620, sans carte graphique dédiée, 32 Go de RAM.
- La machine convient au montage vertical simple en 1080p.
- Elle n’est pas adaptée à la génération locale régulière de vidéos IA.

### Vidéo de référence analysée le 20 août 2026

- Durée : environ 61 secondes.
- Format : 576 × 1024, ratio 9:16, 30 fps.
- Sujet : visite subjective d’une cabane dans un arbre.
- Les textes visibles sont incrustés dans les pixels de la copie MP4 ; aucune piste de sous-titres séparée n’a été détectée.
- Pour publier, créer des images originales. Ne pas supprimer le texte de la vidéo d’un autre créateur.

### Prototype local

- Un prototype a été produit avec des images originales assemblées par FFmpeg.
- Ce résultat est utile comme animatic, mais les images fixes avec zooms et transitions produisent encore un effet de diaporama.
- Pour obtenir un mouvement de caméra crédible, utiliser un outil image-vers-vidéo en ligne ou une machine équipée d’un GPU adapté.

### Services gratuits image-vers-vidéo

Options vérifiées le 20 août 2026 :

- **Pika** — <https://pika.art/> : crédits mensuels gratuits, image-vers-vidéo et sortie limitée à 480p selon l’offre affichée. Premier choix à tester.
- **Adobe Firefly** — <https://firefly.adobe.com/> : générations gratuites quotidiennes limitées et possibilité d’utiliser une image comme première image. La disponibilité varie selon le pays et le compte.
- **Runway** — <https://app.runwayml.com/> : 125 crédits gratuits uniques selon l’offre vérifiée, avec watermark sur le forfait gratuit et modèles variables.
- **Luma Dream Machine** — <https://dream-machine.lumalabs.ai/> : crédits gratuits limités, résolution brouillon, watermark et usage non commercial selon l’offre vérifiée.

Ordre recommandé sans budget : Pika, puis Google Flow, puis Runway ou Luma pour quelques essais.

Adobe Firefly n’est pas une solution gratuite fiable à prioriser : les essais ont été instables pour l’import des images, le lancement du rendu et l’export, avec des limites gratuites peu pratiques. Préférer Pika, Google Flow ou une autre solution gratuite vérifiée.

Les offres gratuites et leurs limites peuvent changer. Vérifier la situation au moment de l’utilisation, sans jamais ajouter de carte bancaire.

## 5. Règles de rédaction des prompts vidéo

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

## 6. Interface web de l’application existante

Pour l’application web existante, toute image, tout prompt ou tout résultat que l’utilisateur doit consulter, copier ou récupérer doit être disponible depuis son interface web. Pour le nouveau logiciel natif, l’équivalent doit être consultable, copiable ou téléchargeable depuis l’application de bureau; une page web n’est pas requise.

L’interface doit :

- afficher clairement l’image concernée ;
- afficher le nom ou l’étape correspondante ;
- proposer une action de copie ou de téléchargement depuis cette même interface.

Ne pas demander à l’utilisateur de retrouver ces éléments dans un dossier local, un fichier temporaire, une autre conversation ou un outil externe. Les outils externes servent uniquement à la génération ou au montage après récupération depuis l’interface.

La même exigence vaut pour la mémoire et pour tout élément de `project/` : quand `memory/index.md`, un compte rendu ou un document de dossier est utile à l’utilisateur, l’interface web ou l’application de bureau doit le montrer et permettre d’en copier ou télécharger le contenu. Un fichier local ou un outil externe ne remplace jamais cet accès.

## 7. Identité et liaison des projets de production / CapCut

### Vocabulaire exact

- Un **projet de production** est la ligne D1 de la table `content_production_projects`, servie par `/api/content-production/projects`. Elle porte le titre, le `projectId` (forme `projet-<uuid>`) et la liaison CapCut. C’est elle que le registre `project/` référence.
- Les fichiers de données écrivent « projet Studio » et « Identifiant Studio (`projectId`) » : c’est un **libellé historique** de `Info.md`, d’`Index.md` et de l’analyse Rust qui les lit (`project_registry_sync.rs`, `dossiers.rs`). Il désigne le projet de production ci-dessus, jamais la route `/studio`. Ce libellé est un format de données : ne pas le renommer, et ne pas le comprendre comme une dépendance à `/studio`.
- La **surface `/studio`** (route, `/api/studio/projects`, table `studio_projects`, `app/features/studio/`) est le flux en échec déclaré au §2. Elle n’est plus écrite et ne fonde aucune identité.
- Un **projet CapCut** est un projet local réel de CapCut Desktop contenant sa timeline, ses pistes, ses médias et un identifiant technique `draftId`.
- Un **projet CapCut sélectionné** est le projet CapCut local explicitement choisi par l’utilisateur pour l’opération en cours. Sa sélection ne crée pas de liaison avec un projet de production.
- Un **projet de production actif** est le projet actuellement ouvert dans Track Content et qui reçoit les associations et les données de travail de l’interface.
- Une **liaison projet / CapCut** (libellé des données : « liaison Studio / CapCut ») est une association persistante entre un seul `projectId` et un seul `draftId`. Elle ne copie, ne déplace et ne modifie pas automatiquement le projet CapCut.

### Unicité obligatoire

- Un projet de production peut être lié à un seul projet CapCut au maximum.
- Un projet CapCut peut être lié à un seul projet de production au maximum.
- Toute tentative qui viole cette unicité doit être refusée avant la sauvegarde.

### Correspondance exacte des titres

- Une liaison n’est autorisée que si le titre ou l’appellation du projet de production et celui du projet CapCut sont exactement identiques.
- Ne jamais utiliser un titre similaire, un chemin, une durée, un identifiant seul ou une autre approximation pour établir la correspondance.
- Aucun renommage automatique ne doit contourner cette règle.
- Si les titres diffèrent, bloquer la liaison jusqu’à une correction explicite du titre.

Cette section n’énonce que l’invariant. La procédure de rapprochement — inventaire préalable, attribution des dossiers historiques, cas bloquants, reprise d’une liaison partielle — appartient à `project/AGENTS.md` § « Identité, liaison et rapprochement ».

## 8. Mémoire opérationnelle

### Organisation

- La mémoire durable du projet se trouve dans `memory/`.
- Le seul fichier autorisé directement à la racine de ce dossier est `memory/index.md`.
- `memory/index.md` est le point d’entrée obligatoire pour tout agent(LLM).
- ne jamais implémenté ni me parler de droit ou question lié au droit d'un video parce que elles sont déjà connu

### Lecture obligatoire avant certaines actions

Avant toute action concernant CapCut, l’automatisation vidéo, l’interface de production ou une erreur déjà rencontrée :

1. Lire `memory/index.md`.
2. Lire le ou les comptes rendus pertinents dans le dossier daté indiqué par l’index.

### Convention des comptes rendus

- Utiliser le format `memory/YYYY-MM-DD/<slug>.md`.
- Chaque compte rendu doit consigner les faits observés, la cause confirmée, la résolution appliquée, la prévention à conserver et la validation réalisée.
- Après une résolution importante, mettre à jour le compte rendu du jour et ajouter une ligne synthétique dans `memory/index.md`.
- Ne jamais créer de nouvelle mémoire à la racine du projet.
- Ne pas réutiliser l’ancien fichier `MEMOIRE_CAPCUT_COMPARATIF.md`.

### Répartition des consignes entre fichiers

- Une règle est écrite dans **un seul** fichier. Ailleurs, un pointeur nommant le fichier propriétaire, jamais une reformulation. Un correctif d’incident met à jour le fichier propriétaire et vérifie que les pointeurs restent vrais; il ne se répercute plus dans plusieurs fichiers.
- `AGENTS.md` (ce fichier) : règles transversales permanentes de conduite, contraintes dures, politique des moteurs et contrats d’interface. Test d’appartenance : la règle s’applique aussi quand aucun dossier de production n’est concerné.
- `project/AGENTS.md` : tout ce qui touche au registre `project/` — identité, dossiers, `Info.md`, `plan.md`, `Prompts.md`, `users.md`, cycle création / liaison / archivage, audit et projection Desktop. Test : la règle change si un dossier est ajouté, renommé ou archivé.
- `tools/video-production/README.md` et `tools/agent-script-registry.mjs` : comment lancer une commande, ses options, ses garde-fous. Test : la règle se vérifie en exécutant le script.
- `native/track-content-desktop/docs/` : plan et validation du logiciel de bureau.
- `memory/` : faits datés, incidents, mesures et preuves opérationnelles; jamais une règle permanente.
- Une règle transversale ne descend pas dans un fichier spécialisé; un détail procédural ne monte pas ici, car le contenu de ce fichier est injecté dans chaque tâche.

## 9. Notes brouillonnes et archivage

- Les pensées brouillonnes à nettoyer et organiser avec Obsidian se trouvent dans `C:\Users\kevin\Allproject\track_content\project\espace-editorial\arbreDePenserBroullion`.
- Une note ne doit être archivée qu’après sa mise au propre et son organisation.
- Les notes finalisées doivent être archivées dans `C:\Users\kevin\Allproject\track_content\project\espace-editorial\arbreDePenserBroullion\archived`.

## 10. Architecture React et Redux Toolkit de l’application web existante

### État partagé

- Les règles de cette section s’appliquent au client web React actuel. Elles n’imposent ni React ni Redux au logiciel natif du §11.
- Le projet utilise React et Redux Toolkit (`@reduxjs/toolkit` et `react-redux`).
- Utiliser Redux Toolkit pour l’état partagé, la logique métier réutilisable, les slices, les middleware et la gestion ou le cache des données serveur avec RTK Query lorsque c’est pertinent.
- Garder dans `useState` uniquement l’état strictement local et temporaire d’un composant, par exemple l’ouverture d’un panneau ou la valeur momentanée d’un champ.
- Ne pas dupliquer l’état global dans des états locaux de composants.

### Infrastructure Redux

- L’infrastructure Redux client se trouve dans `app/store/` : `store.ts`, `provider.tsx`, `hooks.ts`, les slices de session, workspace, brouillons, préférences locales, Atlas et Motion, ainsi que `api.ts` pour RTK Query.
- Le provider est déjà monté dans `app/layout.tsx`.

### Données réseau et persistance

- Utiliser RTK Query pour les données réseau réutilisables de `/v1`, des projets de production (`api/content-production/projects`) et des comparaisons de niche. Ne pas brancher un nouveau consommateur sur l’ancienne query `studioProjects` (`api/studio/projects`) : elle lit `studio_projects`, la table du flux en échec qui n’est plus écrite.
- Les mutations doivent invalider leurs tags.
- Aucun `fetch` métier ne doit être ajouté directement dans un composant lorsqu’un endpoint RTK Query ou un thunk existant couvre le besoin.
- Utiliser les thunks Redux pour commander `workspace-store.ts` et `idea-draft-store.ts`.
- Ces stores restent les autorités de persistance. Ne pas supprimer D1, IndexedDB, les backups, les retries, le mode hors ligne, `BroadcastChannel` ni la résolution de conflits.
- Un composant ne doit pas écrire à la fois dans Redux et dans le store externe.

### Sérialisation et séparation client / serveur

- Le store Redux doit rester sérialisable.
- Ne jamais y placer `File`, `Blob`, `AbortController`, références DOM/canvas, timers, fonctions, URL temporaires, objets CapCut ou fichiers vidéo.
- Les fichiers et URLs temporaires restent locaux ; Redux ne conserve que leurs métadonnées, identifiants et statuts.
- Toute donnée partagée entre environnements doit passer par Redux : session de navigation, projet sélectionné, arbres, brouillons, états de synchronisation, opérations liées au projet, snapshot Atlas/Motion et historique undo/redo.
- Les états de focus, hover, drag en cours, lecture média et champs non sauvegardés peuvent rester locaux.
- Ne pas importer Redux dans les routes serveur, routes API, services serveur, scripts vidéo, automatisations CapCut ou fonctions du domaine pur.
- Redux est une façade client ; les domaines doivent rester testables et indépendants.

### Tests obligatoires après une migration d’état du client web

Après toute migration du store Redux du client web, ajouter ou maintenir des tests couvrant :

- la sérialisation ;
- la navigation ;
- le mode hors ligne ;
- les conflits ;
- les sauvegardes différées ;
- l’invalidation RTK Query ;
- l’isolation par `projectId`.

## 11. Cible du logiciel de production de bureau à deux interfaces

Cette section définit la direction du produit de bureau : conserver l’interface Rust/eframe/egui et intégrer l’interface web `/tools` dans la même fenêtre. La première tranche de code est livrée le 4 octobre 2026; cela ne signifie pas que le parcours quotidien en fenêtre est déjà accepté. Le [plan détaillé](native/track-content-desktop/docs/desktop-hybrid-plan.md) décrit les décisions, lots et portes restantes; le [rapport de validation](native/track-content-desktop/docs/desktop-hybrid-validation.md) distingue code, tests automatisés et essais de fenêtre. Cette direction ne supprime ni ne migre automatiquement l’application web, les données D1/IndexedDB, les dossiers de production ou les projets CapCut existants.

### Cible et pile de prototype

- La première cible est une application Windows avec une fenêtre native et deux destinations distinctes : l’atelier Rust/eframe/egui et les outils web `/tools` locaux intégrés. Une seule WebView2 active peut héberger `/tools` ou **Sites et médias** avec Meta AI, Google Flow, Google Vids, Pexels et Pixabay, sans navigateur externe ni extension. Les profils Tools et Sites sont persistants et distincts; aucune connexion Chrome/Edge n’est transférée. Le runtime WebView2 doit déjà être présent et n’est jamais téléchargé automatiquement.
- La politique Tools limite la navigation principale à l’origine loopback vérifiée et aux parcours locaux autorisés; ses API, assets et téléchargements sont recensés séparément. Elle ne donne aucun hôte supplémentaire à Sites. Aucun JavaScript ni shell libre n’est accepté; les messages internes éventuels sont du code applicatif fixe, versionné, lié à la session et sans commande de mutation libre.
- Les seuls parcours métier Sites exposés aux agents sont actuellement `media.search` et `media.download` de Pexels/Pixabay par API officielle, avec clés dans le Gestionnaire d’informations d’identification Windows, file SQLite idempotente et bail du scheduler partagé. Les autres commandes `sites` ouvrent un fournisseur ou gèrent une tâche. Les demandes JSON sont strictement versionnées et liées à un projet; aucun JavaScript ni shell libre n’est accepté. Les actions Meta AI, Flow et Google Vids restent indisponibles tant que leur parcours gratuit connecté n’a pas été observé et vérifié.
- Pile de prototype recommandée : **Rust + eframe/egui natif** pour le premier binaire de bureau et son ordonnanceur. Le poste a Rust/Cargo 1.90, Visual Studio Build Tools/MSVC et Windows SDK; aucun SDK .NET n’est actuellement installé. Ce constat rend Rust plus directement essayable ici, mais ne prouve pas qu’il accélère FFmpeg ou les autres outils externes. La proposition reste à éprouver sur l’interface, le lancement des outils enfants, la distribution et un flux complet.
- Le worker organise les tâches et appelle les outils spécialisés. FFmpeg sert aux conversions et contrôles; CapCut reste l’éditeur final; Audacity et HyperFrames sont pilotés par des adaptateurs adaptés à leurs capacités réelles.
- Les recettes sont des manifestes versionnés avec des entrées déclarées, dépendances, capacités requises, contrôles, reprises, estimations de RAM/CPU et verrous de ressources. Paralléliser les tâches indépendantes dans le budget mesuré, garder une réserve mémoire système configurable et sérialiser les écritures sur un même brouillon CapCut.
- Réutiliser la typologie éditoriale de `project/TYPOLOGIE_CONTENU_VIDEO.md` et construire des profils exécutables qui précisent quand une source utilisateur est requise et quand l’agent peut créer des médias.
- Le worker conserve l’état durable des tâches et des sorties. Garder les médias sur disque; utiliser une base locale légère pour l’état et les références.
- Node/TypeScript et Python restent les runtimes des scripts spécialisés qui dépendent de ces outils ou bibliothèques. Rust orchestre les processus, les ressources, les reprises et le cache; ne réécrire un moteur média dans Rust que si un profil démontre un goulot propre au projet. Un gain observé sur un rendu vient d’abord de sa chaîne de filtres et du nombre d’encodages, pas du langage du lanceur.
- Les nouvelles commandes destinées aux agents doivent être déclarées dans un registre contrôlé. Le référencement dans `package.json` et `tools/video-production/README.md` s’applique aux scripts JS/Python de l’écosystème existant; les commandes natives Rust doivent être décrites dans le catalogue et la documentation du logiciel natif, sans ajouter artificiellement une commande pnpm.
- L’exception Sites expose une CLI JSON fermée (`sites catalog/open/preflight/submit/task/pause/resume/cancel`) adossée à SQLite. L’agent ne fournit jamais de JavaScript ni de shell à la page. Une navigation utilisateur suspend l’automatisation; toute reprise doit revérifier le contexte. Pexels et Pixabay peuvent utiliser leurs API officielles avec clés dans le Gestionnaire d’informations d’identification Windows. Meta AI, Flow et Vids restent indisponibles tant qu’un adaptateur connecté n’a pas été observé et validé. Aucun achat ou crédit payant ne doit être déclenché.
- L’agent produit un plan structuré validé par le catalogue avant exécution; il ne reçoit pas un shell libre. Le fournisseur de modèle est interchangeable, sans dépendance par défaut à une API payante. Mesurer séparément le temps du modèle et celui des outils locaux.

### Développement et usage quotidiens

- Travailler et valider depuis le dossier unique du §2; réutiliser les runtimes, dépendances et caches présents. Le lancement quotidien ne doit créer ni copie des sources, ni staging de compilation à partir d’un second arbre source, ni ZIP, ni réinstallation systématique.
- Qualifier d’abord le mode web local de développement, son propriétaire et son stockage D1 durable. Le bypass local existant n’autorise pas un mode production; tout mode production ultérieur exige son propre contrat de session validé.
- Attacher un service compatible déjà actif avant de démarrer une instance. Vérifier identité, versions/capacités, chemins de données et jobs; un port ouvert ou HTTP 200 seul ne suffit pas. Ne pas arrêter un service étranger ou attaché pour libérer un port; ne fermer que les processus possédés, après sauvegarde et traitement des jobs.
- `project/` est la base canonique commune des identités de projet (`folderId`, `projectId`, titre exact et `draftId`). D1/web et SQLite/native gardent l’autorité sur leurs données métier propres et exposent des projections de ce registre; ils ne doivent plus constituer des catalogues concurrents autonomes.
- La synchronisation d’identité entre le registre, `/tools` et Desktop doit passer par un coordinateur contrôlé, idempotent et journalisé. Toute création, liaison, renommage ou modification d’archive doit vérifier les trois côtés avant et après l’opération. Aucun mode ne peut déclarer la parité si le registre source ou un service participant n’a pas répondu.
- Tant que le coordinateur de synchronisation n’est pas intégré aux deux interfaces, les audits de parité sont obligatoires et les mutations d’identité doivent être bloquées si un côté requis est hors ligne. Une copie locale Desktop est un cache importé, pas une autorité distincte; elle doit se rafraîchir depuis le registre avant d’afficher son état comme synchronisé.
- Une navigation peut transmettre des IDs vérifiés, mais ne crée ni liaison ni import implicite. Toute action liée revalide l’identité, le titre exact, le propriétaire pertinent et le `draftId`; sérialiser les écritures sur un même brouillon via le scheduler partagé.
- La parité native complète des 18 modules et la distribution autonome ne sont plus des conditions préalables à l’usage hybride. Le premier parcours quotidien doit être validé de bout en bout; poursuivre ensuite les améliorations natives par besoin réel. Conserver les anciens paquets et leurs preuves historiques sans les présenter comme validation de l’intégration.

### Parcours commun des agents

- La CLI locale fermée est l’interface commune aux agents de code; commencer par l’index spécialisé `native/track-content-desktop/docs/agent-first/INDEX.md`, puis consulter `native/track-content-desktop/docs/agent-first-cli.md` pour le protocole JSON v1 et le chemin du binaire installé.
- Commencer par `--compact agent context`, choisir un `project_id` de façon explicite, puis lire `tool <module-id>` avant d’agir. N’inférer ni le projet sélectionné dans la GUI ni la parité d’un module depuis sa seule présence au catalogue; utiliser uniquement les commandes affichées et leur `execution_status`.
- Préférer `--compact`, les pages et `show --summary` aux historiques complets. Lire les textes d’artefacts par tranches avec `next_offset_bytes`; exporter un fichier complet seulement si nécessaire.
- Pour répartir un plan entre agents, réserver chaque tâche avec `next-task <run-id> --claim <agent-id>` et transmettre ce même `agent_id` à `submit-task`. La réservation évite le travail en double; libérer une tâche abandonnée ou la laisser expirer.
- Respecter les reçus d’approbation Desktop et les états explicitement bloqués. Une action absente de `available_native_commands` n’est pas pilotable par la CLI; signaler l’écart au lieu de simuler une commande ou de contourner la confirmation.

### Mesure avant promesse

- Ne pas annoncer de gain de vitesse ou de qualité sans mesures comparables par étape sur la machine cible.
- Mesurer au minimum le temps jusqu’au premier aperçu, la durée totale, la reprise après interruption, les recalculs évités par cache, les erreurs, le CPU et la mémoire.
- La machine de référence documentée n’a pas de GPU dédié; vérifier les exécutables, versions, codecs et capacités matérielles réels avant de sélectionner les réglages de rendu ou de génération.
- Le renderer HyperFrames du dépôt lance Chromium headless. Cela ne constitue pas une interface navigateur ni une automatisation d’interface; si la contrainte est d’interdire aussi tout processus Chromium, remplacer d’abord ce renderer.

### Transition

- Préserver le produit web actuel et ses données pendant l’intégration et la progression natives.
- Pour une demande de logiciel de bureau, limiter les changements `/tools` à la maintenance et à l’interopérabilité requise par le plan hybride : contexte explicite, session, diagnostics, sauvegardes, copie/téléchargement et messages internes contrôlés. Les nouvelles fonctionnalités métier restent prioritairement dans le logiciel natif; ne pas relancer un portage global comme préalable à l’usage quotidien.
- Ne supprimer ou convertir aucun projet CapCut, dossier de production, base ou média dans le cadre de cette transition sans demande explicite.

## 12. Migration progressive de Remotion vers HyperFrames

- L’objectif est de migrer progressivement les compositions et outils vidéo Remotion du dépôt vers HyperFrames, puis de retirer uniquement les éléments Remotion correspondant à une conversion réussie. Ne pas supprimer Remotion globalement tant qu’une composition, un runner ou un autre consommateur reste actif.
- Pour chaque composition Remotion `.tsx`, produire un composant/générateur HyperFrames `.ts` sans JSX. Séparer strictement les props et la logique de données, le template HTML, les styles Tailwind et l’animation CSS/GSAP. Les helpers de timing doivent être purs, déterministes et convertir les frames Remotion en secondes avant le rendu; toute composition GSAP doit rester seekable.
- Préserver le comportement visible, les médias, la cadence, les transitions et la durée du composant source. Rechercher une primitive HyperFrames adaptée avant de réécrire un effet visuel nommé; consigner les écarts dans des notes de traduction.
- Avant traduction, lire le workflow `remotion-to-hyperframes`, lancer son contrôle de source et arrêter la traduction si un blocage de déterminisme s’applique. Migrer les compositions indépendamment afin qu’un blocage ne retarde pas les autres.
- Une conversion n’est réussie qu’après contrôles HyperFrames réussis et comparaison du rendu HyperFrames au rendu Remotion de référence avec les mêmes dimensions, fps, médias et format d’image; inspecter une bande d’images quand la comparaison échoue. Respecter le scheduler partagé pour les rendus.
- Après réussite, retirer seulement la composition Remotion et ses références devenues inutiles (imports, enregistrement, runner ou entrée de registre propres à cette composition). Ne retirer une dépendance Remotion partagée que lorsque l’inventaire prouve qu’aucun autre consommateur ne l’utilise.
- Conserver un état de migration vérifiable dans `memory/index.md`; distinguer clairement les ports commencés, validés, bloqués et les éléments effectivement supprimés.
