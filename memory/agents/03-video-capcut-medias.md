# CapCut, vidéo et médias

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Règles CapCut et vidéo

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
- Pour publier, créer ses propres images : le texte incrusté dans les pixels d’une vidéo d’un autre créateur n’est pas une ressource du projet, et une source étrangère ne se nettoie pas pour devenir un livrable.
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
- Réaliser ensuite le montage uniquement dans CapCut, au format vertical 9:16.
- Utiliser FFmpeg uniquement pour les conversions ou les contrôles techniques, jamais comme éditeur de montage.
- Utiliser uniquement une musique de la bibliothèque TikTok ou une piste dont la licence autorise l’usage.

## Références techniques et chemins exécutables

### Préparation obligatoire

- Consulter `OUTILS_VIDEO_OPEN_SOURCE.md` avant de choisir ou d’installer un outil. Ce fichier est l’autorité unique de l’analyse de la machine (§1-§2) et du catalogue d’outils open source (section 3 de `OUTILS_VIDEO_OPEN_SOURCE.md`) : son contenu n’est pas recopié ici.
- Conséquence exécutoire, valable tant que la machine ne change pas : aucun GPU dédié, donc la génération locale régulière de vidéo IA n’est pas un chemin de production de ce projet.

### Chemins de média réellement exécutoires par un agent

Un agent ne s’engage sur un média que par un chemin qu’il peut lancer lui-même, sans navigateur ([Automatisation](./02-budget-automatisation.md)). État vérifié de ce dépôt :

- Médias existants : uniquement les parcours Sites exposés aux agents, `media.search` et `media.download` de Pexels et Pixabay (la section « Éditeur et ressources » de ce document, `memory/agents/07-logiciel-de-bureau.md`).
- Image fixe, mouvement et rendu : composition HyperFrames, encodage FFmpeg à partir d’assets déjà sur disque, titres, formes, schémas et transitions natifs CapCut, extraction d’images sur un brouillon lié.
- Voix : les scripts du registre (la section « Voix de synthèse » de ce document).
- **Générer une image ou un clip image-vers-vidéo n’est pas un chemin agent** : aucun script de `tools/agent-script-registry.mjs` et aucun parcours Sites ne le font. Les services de ce type (Pika, Firefly, Runway, Luma, Flow, Meta AI) ne sont pas des surfaces que l’agent peut consulter ou piloter ; y passer violerait l’interdiction du navigateur décrite dans [Budget, espace de travail et automatisation](./02-budget-automatisation.md).

Quand la stratégie visuelle (la section « Éditeur et ressources » de ce document, « Workflow recommandé ») retient une image générée ou un clip image-vers-vidéo, l’agent prépare l’image originale et le prompt exact conforme au la section « Règles de rédaction des prompts vidéo » de ce document dans le dossier de production, puis déclare explicitement que la génération est une **action de l’utilisateur, hors des chemins automatisables du projet**. Il ne promet aucun résultat, ne qualifie rien de vérifié tant que le fichier n’est pas revenu, et ne cherche pas un autre site à la place. Le média obtenu revient ensuite comme tout média externe (la section « Éditeur et ressources » de ce document).

- Les faits datés du 20 août 2026 (offre image-vers-vidéo gratuite, vidéo de référence analysée, leçon de l’animatic FFmpeg) sont dans `memory/2026-10-07/agents-section-4-dated-facts.md` : ce sont des observations, et non des consignes.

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
