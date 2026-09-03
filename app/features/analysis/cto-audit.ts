export const auditTitle = "Trois espaces, une seule chaîne de données";
export const auditDate = "31 août 2026";
export const auditSummary = "Audit initial et suivi de correction : l’Arbre de pensée, le Studio et le Deck partagent désormais le même projet dans un parcours local unifié, avec des règles de sauvegarde communes. Les limites restantes concernent surtout les médias binaires locaux, les générations externes et le montage manuel.";

export const findings = [
  {
    id: "F01", priority: "P0", title: "La V3 ne transmet pas la variante au Studio",
    observed: "La V3 sauvegarde un seul V3State dans track-content-v3-thought-tree-v1. Il contient pensées, sources et variantes, mais aucun ideaId racine ni projectId de production. Le bouton « Préparer dans V2 » ouvre l’onglet Production de la V3 ; « Ouvrir V2 » est ensuite un simple lien vers /v2.",
    impact: "Choisir « Gestes de rénovation » ne crée ni ne met à jour le brief du Studio. Le même titre prérempli dans les deux pages donne une impression de continuité sans relation enregistrée.",
    recommendation: "Créer une action explicite « Préparer cette variante ». Elle conserve ideaId, variantId et leur révision, crée un projet une seule fois et ouvre ce projet précis. Un second clic retrouve le projet existant.",
    evidence: "content-thought-tree-v3.tsx : V3State, chooseVariant, MapView et ProductionView ; content-production-studio.tsx : activeProjectId. Aucun appel API de transfert dans la V3."
  },
  {
    id: "F02", priority: "P0", title: "Le Deck travaille sur une autre histoire",
    observed: "SCENES, ACCOUNTS, STATUS_GRID et INITIAL_EVENTS sont codés en dur dans le Deck : six scènes de cabane, quatre comptes et un historique de mai 2025. Le Studio contient un modèle de rénovation avec douze scènes et douze images. Le Deck ne consomme pas /api/content-production/projects.",
    impact: "Le changement de projet dans le Studio ne change aucune scène du Deck. Les compteurs de clips et de comptes décrivent la démonstration, pas les fichiers réellement produits pour la maison.",
    recommendation: "Alimenter cockpit, matrice et validation avec les scènes du projectId actif. Garder la cabane dans un mode Démonstration explicite et isolé. Ne jamais convertir les quatre comptes affichés en connexions authentifiées présumées.",
    evidence: "dola-operations-deck.tsx : constantes SCENES/ACCOUNTS, storageKeyForPlatform et props des trois vues ; domaine content-production.ts : makeDefaultProductionProject."
  },
  {
    id: "F03", priority: "P0", title: "Les libellés de progression ne prouvent pas la production",
    observed: "Dans le Studio, animation est prête dès que animationNote est non vide ; capcut dès que capcutNote est non vide. Les miniatures de référence, animation et montage réutilisent les images du projet. Dans le Deck, Téléchargé est affiché comme VALIDÉ.",
    impact: "Une consigne écrite peut donner « Images animées : prêt » sans vidéo. Un téléchargement déclaré peut passer pour une validation humaine. Le 0/13 validé et les 10 étapes prêtes ne sont pas nécessairement contradictoires : ils mesurent deux choses différentes, insuffisamment explicitées.",
    recommendation: "Séparer préparation, exécution, présence du fichier et décision humaine. Afficher par exemple « Consigne prête », « Aucun clip importé », « Clip à examiner », « Clip validé ». La disponibilité d’un média ne vaut pas validation.",
    evidence: "content-production-studio.tsx : getStageCompletion, OverviewPreview, overviewAssets ; dola-operations-deck.tsx : CockpitView. Reproduction isolée : animationReadyWithoutVideo=true et capcutReadyWithoutVideo=true."
  },
  {
    id: "F04", priority: "P0", title: "La validation et l’export du Deck sont simulés",
    observed: "ClipPreview affiche une image, un filtre et une progression temporisée, sans lecteur vidéo. Le nombre de différences est fixe. La décision vise toujours validationCellA ; le choix de variante ne sélectionne pas un fichier réel. validationDecision n’est pas sauvegardé. prepareCapCutPack change un booléen et ajoute un événement, sans créer d’archive.",
    impact: "L’utilisateur peut croire avoir comparé deux clips, validé la bonne variante et préparé des médias alors qu’aucun de ces résultats n’est produit. Les noms .mp4 et chemins affichés sont des chaînes de démonstration, pas une preuve d’existence.",
    recommendation: "Importer le vrai média, lire son URL et enregistrer une décision sur son assetId exact. Produire un pack téléchargeable qui contient effectivement les clips retenus et son manifeste. Tant que cela manque, annoncer « Simulation » et désactiver les validations de production.",
    evidence: "dola-operations-deck.tsx : ClipPreview, ValidationView, handleValidationDecision, prepareCapCutPack et effet de persistance."
  },
  {
    id: "F05", priority: "P1", title: "La V3 partage un modèle de code, pas les données éditées",
    observed: "La V3 importe quatre entrées de RENOVATION_VIDEO_ASSETS. Le Studio initialise ses assets depuis ce même catalogue, puis modifie sa propre copie. Les détails de la carte V3 viennent largement de branchContent, avec un choix de variante écrit en dur. « Télécharger la fiche » exporte l’arbre éditorial sans le prompt ni les métadonnées de l’image sélectionnée.",
    impact: "Un prompt corrigé ou une image validée dans le Studio reste ancien dans la V3. La fiche téléchargée ne correspond pas entièrement à la fiche affichée. La vignette de la source TikTok utilise en outre une image originale de rénovation : elle doit être signalée comme illustration, pas comme capture de preuve.",
    recommendation: "Lire les assets et variantes par leurs identifiants depuis le registre commun. Construire l’inspecteur avec les valeurs courantes. Exporter la fiche exacte affichée, avec image, scène, prompt, révision et provenance. Séparer source étudiée et média original.",
    evidence: "content-thought-tree-v3.tsx : renovationAssets, branchContent, initialState.sources, ProductionView, buildMarkdownExport."
  },
  {
    id: "F06", priority: "P1", title: "La synchronisation n’est pas observable ni garantie",
    observed: "La V3 et le Deck écrivent dans localStorage. Le Studio utilise localStorage puis une API D1 avec un repli mémoire côté serveur. Un succès HTTP suffit pour afficher « D1 synchronisé » ; la réponse ne précise pas le support réellement utilisé. Certains échecs d’écriture locale sont ignorés. Aucune écoute storage/BroadcastChannel n’a été trouvée dans ces trois composants.",
    impact: "Deux onglets ouverts peuvent garder des versions différentes. Une sauvegarde en mémoire peut être présentée comme durable. Après une erreur API, l’autosauvegarde du Studio s’arrête tant que son état reste local ; la reprise dépend d’une action ou d’un rechargement.",
    recommendation: "Retourner backend, revision et savedAt ; afficher « Navigateur », « D1 locale » ou « D1 distante » selon la réalité. Signaler les échecs. Notifier les autres onglets après la sauvegarde, puis relire la version canonique. Prévoir une reprise des changements en attente.",
    evidence: "content-production-studio.tsx : persistProjectRemotely et effets de sauvegarde ; content-production-project-service.ts : database/memoryProjects ; V3 et Deck : effets localStorage. Le fonctionnement réel du binding distant n’a pas été audité."
  },
  {
    id: "F07", priority: "P1", title: "Une sauvegarde complète peut écraser une autre modification",
    observed: "Le Studio fusionne les projets entiers selon updatedAt fourni par le client, puis envoie tout le JSON par PUT. Le serveur utilise aussi cet horodatage pour arbitrer. Le client ne lit pas le projet retourné. Aucune révision attendue n’empêche deux modifications concurrentes de remplacer le même document.",
    impact: "Si l’onglet A modifie le titre et B le script depuis la même ancienne version, la dernière sauvegarde peut perdre le titre de A. L’horloge de l’ordinateur ne constitue pas un verrou fiable.",
    recommendation: "Ajouter une révision attribuée par le serveur. Chaque commande envoie expectedRevision et commandId. La mise à jour est atomique ; une version dépassée retourne un conflit explicite. Appliquer la réponse serveur au cache. Conserver un brouillon en cas de conflit, sans écrasement silencieux.",
    evidence: "content-production-studio.tsx : mergeProjects, projectTimestamp, persistProjectRemotely ; content-production-project-service.ts : saveContentProductionProject et clause ON CONFLICT. Reproduction isolée : un changement de titre indépendant est perdu."
  },
  {
    id: "F08", priority: "P1", title: "Les flèches du graphe ne sont pas un moteur de dépendances",
    observed: "Les relations entre étapes sont enregistrées et dessinées, mais getStageCompletion ne les consulte pas. validateStage vérifie seulement les champs de l’étape. reconcileProject retire une validation uniquement si ces champs cessent d’être remplis. Le parseur serveur accepte les indicateurs done/humanValidated fournis.",
    impact: "Changer un script tout en le laissant non vide peut laisser une animation précédemment validée. Relier ou supprimer une flèche ne change pas les règles d’exécution. Une interface seule ne peut pas garantir les transitions métier.",
    recommendation: "Garder les liens éditoriaux libres séparés des prérequis obligatoires. Valider les transitions sur le serveur. En cas de changement du script, du prompt ou de l’image, marquer les résultats dépendants « à revalider » sans supprimer les anciennes preuves.",
    evidence: "content-production-studio.tsx : validateStage, getStageCompletion, reconcileProject ; content-production.ts : parseContentProductionProject. Reproduction isolée : l’animation reste validée après remplacement du script."
  },
  {
    id: "F09", priority: "P1", title: "Les identifiants et la provenance sont incomplets",
    observed: "Le Deck utilise une cellule sceneId-accountId ; son stockage est séparé par fournisseur, mais pas par projet ni utilisateur. Une cellule représente plusieurs notions à la fois : tentative, variante, état et fichier. L’historique est limité à douze entrées. Le contexte V2 ne partage que projectName/sourceName, pas un projet métier.",
    impact: "On ne peut pas représenter proprement trois essais de la même scène sur le même compte, comparer des fournisseurs ou relier un apprentissage à l’essai exact. Les clés navigateur actuelles ne constituent pas une isolation entre utilisateurs du même navigateur.",
    recommendation: "Donner un identifiant stable à chaque idée, projet, scène, révision de prompt, tentative, média et décision. Un fournisseur est un attribut de la tentative. Filtrer chaque requête serveur par propriétaire ; séparer aussi les caches locaux par utilisateur et projet.",
    evidence: "dola-operations-deck.tsx : MatrixCell, INITIAL_CELLS, appendEvent, storageKeyForPlatform ; v2-workspace-shell.tsx : V2ProjectContextState."
  },
  {
    id: "F10", priority: "P1", title: "Le contrat et ses migrations doivent évoluer avant le branchement",
    observed: "ContentProductionProject ne décrit ni tentative de génération, ni fichier vidéo importé, ni retour d’expérience. Le parseur reconstruit une liste de champs connue : ajouter origin ou attempts uniquement côté interface les fait disparaître. La migration des prompts du projet modèle remplace un prompt quand sa version diffère du catalogue.",
    impact: "Un raccordement rapide peut sembler fonctionner à l’écran puis perdre ses liens à la sauvegarde. Une évolution du modèle risque aussi d’écraser un prompt personnalisé du projet de démonstration.",
    recommendation: "Versionner le schéma, adapter lecture et écriture ensemble, et tester chaque migration. Conserver l’ancien prompt comme révision immuable ; ne jamais appliquer un nouveau modèle à une édition utilisateur sans distinguer son origine.",
    evidence: "content-production.ts : ContentProductionProject et parseContentProductionProject ; content-production-studio.tsx : migrateRenovationPromptSet. Reproduction isolée : origin/attempts sont supprimés par le parseur actuel."
  }
] as const;

export const roles = [
  ["Arbre de pensée · V3", "Pourquoi produire ?", "Pensées brutes, sources, observations, hypothèses, variantes et enseignements", "Crée une intention de production ; reçoit le résultat des expériences"],
  ["Production Studio · V2", "Que faut-il produire ?", "Brief, script, scènes, prompts versionnés, médias sources et critères de qualité", "Prépare des tâches ; reçoit les clips, décisions et blocages"],
  ["AI Operations Deck", "Qu’a-t-on essayé et obtenu ?", "Tentatives, fournisseur/session déclarée, import, comparaison et validation", "Exécute le suivi manuel ; renvoie des preuves au projet et à l’idée"],
  ["CapCut", "Comment monter le résultat ?", "Montage final, son, titres et export final", "Reçoit un pack réel ; le fichier exporté revient dans le projet pour contrôle"]
];

export type AuditSection = { id: string; title: string; paragraphs: string[]; bullets?: string[]; table?: { headers: string[]; rows: string[][] } };
export const sections: AuditSection[] = [
  {
    id: "decision", title: "Décision d’architecture",
    paragraphs: [
      "Les trois pages correspondent à trois responsabilités utiles. Il n’est pas nécessaire de les fusionner en une page ni d’ajouter une quatrième version. Le bon investissement est un noyau métier commun, derrière les écrans existants.",
      "Une page lit une vue du même dossier et envoie des actions au même service. Elle ne copie pas librement son état dans une autre page. L’échange doit fonctionner dans les deux sens, mais tous les champs ne doivent pas être modifiables partout : la V3 propose l’intention, le Studio fixe le brief de production et le Deck conserve les essais.",
      "Une idée peut avoir plusieurs variantes, et une variante plusieurs projets si l’utilisateur souhaite des productions distinctes. Le transfert initial garde un instantané de l’intention. Modifier ensuite l’idée ne doit pas réécrire silencieusement un script en production : le Studio propose de comparer et d’accepter la nouvelle intention.",
      "Le projet possède déjà un registre content_ideas, le contrat ContentIdea et /api/ideas pour la veille V1. Réutiliser ce socle en étendant son contrat aux pensées, variantes et expériences, au lieu de créer un second catalogue concurrent. Son POST actuel génère des idées depuis des profils suivis et son PATCH change un statut : ils ne savent pas encore enregistrer librement tout l’arbre V3.",
      "Il existe aussi deux API de projets différentes : /api/studio/projects sauvegarde les anciens StudioPlan, tandis que /api/content-production/projects sert le canvas V2 actuel. Désigner ce dernier comme dossier de production du parcours étudié, puis prévoir un adaptateur explicite pour les anciens plans. Un nom Studio commun ne rend pas leurs contrats interchangeables."
    ], table: { headers: ["Espace", "Question", "Données dont il est responsable", "Communication"], rows: roles }
  },
  {
    id: "modele", title: "Le modèle minimal partagé",
    paragraphs: ["Conserver l’API de projets et son stockage JSON au début, tout en structurant les objets à l’intérieur. Étendre le registre durable d’idées existant et ajouter un lien d’origine dans le projet. Il n’est pas nécessaire de normaliser immédiatement chaque objet en table SQL ni d’introduire des microservices."],
    table: { headers: ["Objet", "Identité et liens", "Règle"], rows: [
      ["Idée / variante éditoriale", "ideaId, variantId, sourceIds, revision", "Une variante éditoriale est un angle, pas une version de clip."],
      ["Projet", "projectId, originIdeaId, originVariantId, originRevision", "Le titre est modifiable ; il ne sert jamais de clé de liaison."],
      ["Scène", "sceneId, projectId, order, targetDurationMs", "L’ordre et la durée sont distincts de l’identifiant stable."],
      ["Révision de prompt", "promptRevisionId, sceneId, inputAssetIds, texte exact", "Une nouvelle édition crée une nouvelle révision ; l’ancienne reste consultable."],
      ["Tentative de génération", "attemptId, sceneId, promptRevisionId, providerId, sessionId éventuel", "Plusieurs essais sont possibles pour une scène et un même fournisseur."],
      ["Média", "assetId, attemptId éventuel, kind, storageKey, hash, durée, dimensions", "Métadonnées et octets sont distincts. Un nom .mp4 ne prouve pas un fichier."],
      ["Décision", "reviewId, assetId, reviewerId, décision, motif, date", "La validation désigne le média exact et la révision des éléments évalués."],
      ["Expérience / apprentissage", "experimentId, ideaId, projectId, attemptIds, reviewIds", "Séparer hypothèse, observation et conclusion ; conserver un retour même négatif."],
      ["Pack CapCut", "packageId, projectId, revision, selectedAssetIds, manifeste", "Une nouvelle sélection invalide le pack courant ; l’ancienne version reste traçable."]
    ]},
    bullets: ["Les objets appartenant à un projet sont contrôlés par ownerUserId + projectId sur le serveur. Une référence vers une scène ou un média d’un autre projet est refusée.", "Séparer les sources d’étude, les médias originaux, la chaîne source et la chaîne de publication. Documenter droits et limites au bon niveau.", "Inclure schemaVersion et une révision serveur. Ne pas utiliser une date client, un nom de fichier ou un titre comme mécanisme de cohérence."]
  },
  {
    id: "flux", title: "Ce qui doit se passer lors d’une vraie production",
    paragraphs: ["Exemple de parcours cible pour « La maison oubliée reprend vie ». Il s’agit de comportements à construire, pas d’actions exécutées pendant cet audit."],
    bullets: [
      "1. V3 : choisir « Gestes de rénovation », puis « Préparer cette variante ». Le serveur crée ou retrouve le projet lié, et conserve les sources, la question, le public et l’angle retenu.",
      "2. Studio : préparer la scène Déblaiement, choisir son image et enregistrer le prompt détaillé. « Préparer une génération » crée une tentative avec l’image source et la révision exacte du prompt.",
      "3. Deck : ouvrir le même projectId et la même sceneId. Afficher l’image, son nom, le prompt intégral, la copie et le téléchargement. L’utilisateur ouvre le fournisseur et génère manuellement. Copier le prompt ne signifie pas que la génération a commencé.",
      "4. Deck : importer le clip obtenu depuis la page. Vérifier que le fichier est lisible, relever durée/dimensions et rattacher les octets à la tentative. Son état devient « À examiner », pas « Validé ».",
      "5. Validation : lire le vrai clip, choisir le média exact, noter les défauts et garder, rejeter ou demander un nouvel essai. Une scène a un clip retenu explicite. Une tentative rejetée reste dans l’historique.",
      "6. Studio : recevoir automatiquement « 1 scène sur 12 avec clip validé », les défauts et la prochaine action. Le pack comprend uniquement les clips retenus dans l’ordre des scènes, avec prompts, provenance et consignes de montage. Un pack partiel doit être annoncé comme tel.",
      "7. V3 : recevoir l’observation « mouvement crédible, raccord à revoir », reliée au clip et au test. L’utilisateur décide d’ajuster le prompt ou l’hypothèse. La réussite technique d’un clip ne prouve pas la performance future de la vidéo.",
      "8. CapCut : montage manuel puis import du fichier final dans le projet. Contrôle qualité et publication restent deux étapes distinctes ; aucun statut Publié sans confirmation et référence de publication."
    ]
  },
  {
    id: "synchronisation", title: "Comment les pages se mettent à jour",
    paragraphs: [
      "Créer un petit client commun et un accès partagé au projet : la route porte projectId, et si nécessaire sceneId ou attemptId. Le contexte React expose le dossier courant et les actions ; il sert au rendu, pas à la sauvegarde durable. Garder la sélection de scène et le fournisseur filtre dans l’URL pour les retrouver après navigation.",
      "Lors d’une modification : commande métier → contrôle propriétaire et révision → écriture atomique → réponse avec état réellement enregistré → actualisation du cache → notification des autres vues. Les destinataires relisent les données ; un message de notification n’est pas une sauvegarde.",
      "BroadcastChannel peut notifier les onglets de même origine et partition de stockage. Le message peut se limiter à projectId + revision. Le cache de l’onglet émetteur est mis à jour directement. Une relecture au retour sur la page couvre les notifications manquées. Référence : MDN, Broadcast Channel API.",
      "L’événement storage constitue une solution de repli entre onglets de même origine ; il n’est pas émis dans la fenêtre qui a effectué l’écriture. Il ne synchronise pas plusieurs machines. Référence : MDN, Window: storage event.",
      "Pour les coupures, garder une file locale de commandes en attente dans IndexedDB et afficher clairement cet état. IndexedDB permet des données structurées et des transactions ; son contenu navigateur n’est pas une sauvegarde externe. Au retour du serveur, rejouer les commandId sans doublon et traiter les conflits. Référence : MDN, IndexedDB API."
    ],
    bullets: [
      "Commandes possibles : promoteVariant, updateScene, createPromptRevision, prepareAttempt, recordManualStart, attachMedia, reviewAsset, selectSceneClip, buildCapcutPackage, recordLearning. Elles sont des contrats à implémenter, pas des API déjà présentes.",
      "Un PUT avec expectedRevision peut suffire à la première tranche ; les commandes plus fines viennent quand le Deck est branché. Une révision dépassée doit produire un conflit 409, pas une perte silencieuse.",
      "Le serveur calcule les compteurs et les permissions de transition. La même fonction métier sert aux trois écrans. Les libellés français restent un affichage de statuts internes stables.",
      "Aucun bus externe, WebSocket permanent, orchestrateur distribué ou API IA payante n’est nécessaire pour le premier parcours sur cette machine."
    ]
  },
  {
    id: "stockage", title: "Un stockage réaliste avec un budget de 0 €",
    paragraphs: [
      "Réutiliser React, TypeScript, l’API et le binding D1 déjà déclarés. Commencer dans l’environnement local actuel, sans achat, nouvelle infrastructure ni ajout de carte bancaire. Le budget nul ne permet pas de présumer qu’un stockage distant supplémentaire sera toujours gratuit.",
      "Le binding local D1 et la base distante sont deux environnements distincts. Les modifications locales ne constituent pas une synchronisation vers la production ; le fonctionnement et la sauvegarde du stockage local doivent être vérifiés avant de le qualifier de durable. Référence : documentation Cloudflare D1, Local development.",
      "Pour les clips, étendre le service de fichiers local déjà utilisé par le projet : import depuis l’interface, copie contrôlée dans un répertoire géré par l’application, identifiant opaque en base, aperçu et téléchargement depuis la même page. Prévoir une API de lecture compatible avec la recherche dans une vidéo. Ne pas stocker de MP4 en base64 dans le JSON des projets.",
      "Le service local doit vérifier l’origine autorisée, la taille et le type de fichier, interdire les chemins arbitraires et ne pas exposer le disque. Son accès nécessite un mécanisme de session adapté. Ne jamais envoyer cookies, mots de passe ou jetons de fournisseurs au Deck.",
      "Si l’interface hébergée doit un jour fonctionner sur d’autres appareils, le stockage local de cette machine ne suffira pas. Définir alors explicitement le transport et les accès aux médias, vérifier le coût et les quotas avant toute activation. R2 est actuellement non déclaré ; aucun stockage distant de médias n’a été activé pendant l’audit."
    ],
    bullets: ["Séparer la sauvegarde du projet et celle des médias. Un export JSON seul contient des références, pas nécessairement les fichiers.", "Offrir depuis l’interface un export de sauvegarde avec manifeste et médias sélectionnés, puis un import contrôlé avec résumé avant application.", "Tester une restauration réelle après arrêt/reprise du serveur ; ne pas confondre redémarrage réussi et sauvegarde vérifiée.", "Conserver CapCut comme seul éditeur. Les offres des générateurs sont à vérifier au moment de l’usage ; l’audit ne garantit aucune capacité gratuite permanente."]
  },
  {
    id: "regles", title: "Règles de validation et de continuité",
    paragraphs: ["Il faut plusieurs dimensions d’état, plutôt qu’un seul statut qui mélange préparation, fichier et validation. Une génération reste manuelle sur le service externe ; l’application suit ce que l’utilisateur déclare et ce qu’elle peut vérifier localement."],
    table: { headers: ["Dimension", "États ou preuve", "Conséquence"], rows: [
      ["Préparation", "Brief incomplet → image choisie → prompt prêt", "Un prompt prêt n’est pas un clip généré."],
      ["Tentative", "Préparée → démarrage déclaré → terminée déclarée / échouée / abandonnée", "Aucun état distant inventé sans intégration réelle."],
      ["Fichier", "Absent → importé → contrôlé / illisible", "Téléchargé chez le fournisseur ne vaut pas importé dans le projet."],
      ["Validation humaine", "À examiner → accepté / rejeté / à refaire", "Décision sur assetId exact, datée, avec raison."],
      ["Actualité", "À jour / à revalider", "Une révision d’entrée a changé depuis la validation."],
      ["Projet", "Clips retenus par scène + contrôles nécessaires", "Le compteur total utilise les scènes requises, pas le nombre brut d’essais."]
    ]},
    bullets: [
      "Un changement du texte du prompt crée une nouvelle révision, conserve les anciens essais et signale leur décalage. Les changements purement éditoriaux sans effet visuel peuvent suivre une règle distincte.",
      "Ne pas autoriser la suppression d’une flèche libre à désactiver un contrôle de droits ou de qualité. Les liens de réflexion et les dépendances bloquantes n’ont pas la même fonction.",
      "Les prompts vidéo doivent garder scène de référence, personnages et positions, vêtements et objets, chronologie minutée, caméra, continuité, physique et interdictions du projet. La présence d’un texte non vide ne prouve pas cette qualité.",
      "Un fichier accepté avec watermark ou droits non clarifiés reste bloqué pour publication, même si sa qualité visuelle convient."
    ]
  },
  {
    id: "migration", title: "Ordre de réalisation recommandé",
    paragraphs: ["Livrer par petits parcours vérifiables. L’objectif initial est un seul cas complet : une variante → un projet → une scène → un clip réel → une décision → un apprentissage. Élargir ensuite aux douze scènes et aux autres modules."],
    table: { headers: ["Lot", "Travail", "Critère de sortie"], rows: [
      ["0 · Rendre l’état honnête", "Afficher le mode Démonstration, distinguer les statuts, exporter les états existants avant migration.", "Aucune simulation n’est présentée comme un fichier ou une sauvegarde vérifiée."],
      ["1 · Fixer le contrat", "schemaVersion, identifiants stables, origine du projet, révision serveur et migration additive.", "Tous les liens survivent à une sauvegarde/relecture ; aucun prompt utilisateur remplacé."],
      ["2 · V3 ↔ Studio", "Persister les idées, promouvoir une variante sans doublon, conserver projectId dans les liens.", "Le Studio reçoit la bonne intention ; la V3 retrouve le projet et son avancement."],
      ["3 · Studio ↔ Deck", "Remplacer SCENES/ACCOUNTS fictifs par scènes et tentatives réelles ; partager le cache.", "Le Deck affiche les douze scènes du projet choisi et la dernière révision du prompt."],
      ["4 · Fichiers et validation", "Importer/lire les vrais clips, enregistrer les décisions, construire le pack CapCut.", "Le média B validé est celui du pack ; le fichier rejeté n’y entre pas."],
      ["5 · Retour et robustesse", "Apprentissages dans V3, reprise après coupure, conflits, sauvegarde/restauration.", "Deux onglets restent cohérents, une panne ne perd pas le travail et une restauration est démontrée."]
    ]},
    bullets: [
      "Conserver les anciennes données en lecture seule pendant la migration. Préparer un rapport des éléments importés, ignorés ou ambigus. Ne supprimer aucune clé historique avant vérification et sauvegarde récupérable.",
      "La V3 ancienne n’ayant pas de projet lié, proposer un rattachement explicite ; ne pas fusionner automatiquement parce que deux titres se ressemblent. La cabane du Deck reste une démonstration séparée de la rénovation.",
      "Normaliser dates, ordres et durées ; garder les identifiants existants via une table de correspondance. Pour un événement historique sans clip vérifiable, conserver la déclaration sans inventer les octets.",
      "L’import doit être relançable sans doublon et permettre un retour à la sauvegarde. Les tests de migration doivent inclure schéma ancien, données partielles et stockage corrompu.",
      "Ne pas lancer simultanément une refonte graphique, un changement de framework et une normalisation complète de la base : ils compliqueraient l’identification des pertes de données."
    ]
  },
  {
    id: "recette", title: "Comment prouver que les pages communiquent",
    paragraphs: ["Ces scénarios sont les critères d’acceptation du raccordement futur. Ils ne sont pas annoncés comme déjà réussis."],
    bullets: [
      "Choisir une variante V3, préparer la production, revenir en arrière puis recommencer : un seul projet lié et la bonne variante.",
      "Ouvrir deux projets, chacun avec sa scène 01 : aucun prompt, essai ou clip ne traverse la frontière du projet.",
      "Modifier un prompt dans le Studio et observer la V3 et le Deck ouverts : même nouvelle révision, ancien essai conservé et indiqué à revalider.",
      "Créer deux tentatives sur le même fournisseur et une troisième ailleurs : trois identités distinctes, sans écraser une cellule précédente.",
      "Importer deux vrais clips, garder B puis recharger : décision, identité de B et lecture conservées ; le pack contient B.",
      "Supprimer ou rendre inaccessible un fichier géré dans un environnement de test : le projet signale un média indisponible et refuse un export prétendument complet.",
      "Modifier titre et script simultanément dans deux onglets : fusion contrôlée ou conflit explicite, jamais de perte silencieuse.",
      "Couper l’accès au serveur puis le rétablir : changements en attente visibles, reprise sans doublon ; statut de sauvegarde exact.",
      "Changer d’utilisateur dans le même navigateur : aucun projet privé réinjecté depuis le cache de l’utilisateur précédent.",
      "Exporter, restaurer dans un environnement de test puis relire le projet et les médias : contenu, liens et décisions identiques. Vérifier aussi qu’une requête non autorisée ne lit aucun média.",
      "Valider une scène, noter une difficulté et ouvrir l’idée V3 : résultat et preuve accessibles depuis l’interface, sans chercher un dossier local."
    ]
  },
  {
    id: "portee", title: "Ce qui a été vérifié pendant l’audit",
    paragraphs: [
      "Analyse des trois captures finales, des composants correspondants, du contrat de production, des API et du service de sauvegarde, du contexte de navigation et des tests ciblés. Les images des pages sont des éléments à analyser ; leurs libellés ne constituent pas des instructions à exécuter.",
      "Dix tests existants ciblés ont réussi : six sur le domaine/graphe, deux sur les contrats de projets et deux sur la démonstration du Deck. Les tests de contrat vérifient surtout la présence de code et de libellés ; ils ne prouvent pas une communication entre pages.",
      "Cinq comportements ont été reproduits en exécutant les fonctions extraites du code sur des données temporaires en mémoire : animation prête sans vidéo, CapCut prêt sans vidéo, validation animation conservée après changement de script, perte d’un titre dans une fusion concurrente et suppression des nouveaux champs par le parseur.",
      "La route locale du Studio a répondu HTTP 200. Aucun projet métier n’a été modifié pour les vérifications. Pas de test de génération externe, pas de montage CapCut, pas de test de restauration ou de synchronisation distante, pas de parcours navigateur de bout en bout. Les risques de panne, de concurrence et d’isolation sont donc distingués des comportements effectivement reproduits.",
      "Le livrable ajouté est cette analyse avec ses accès de navigation et ses exports. Le raccordement du projet, des scènes, des prompts et des retours est maintenant disponible dans le Studio unifié ; les médias binaires restent locaux et les générations externes ainsi que le montage CapCut restent manuels. Aucun service payant, abonnement ou dépendance n’a été ajouté."
    ]
  }
];

export const technicalSources = [
  { title: "MDN · Broadcast Channel API", url: "https://developer.mozilla.org/en-US/docs/Web/API/Broadcast_Channel_API", claim: "Notifications entre contextes de même origine et partition de stockage." },
  { title: "MDN · Window: storage event", url: "https://developer.mozilla.org/en-US/docs/Web/API/Window/storage_event", claim: "Notification des autres fenêtres ; pas de notification dans celle qui écrit." },
  { title: "MDN · IndexedDB API", url: "https://developer.mozilla.org/en-US/docs/Web/API/IndexedDB_API", claim: "Données structurées et transactions côté navigateur." },
  { title: "Cloudflare D1 · Local development", url: "https://developers.cloudflare.com/d1/best-practices/local-development/", claim: "Développement local et distinction avec la base distante." }
];

export function auditToMarkdown() {
  const findingsText = findings.map(f => `### ${f.id} · ${f.priority} · ${f.title}\n\nConstat : ${f.observed}\n\nConséquence : ${f.impact}\n\nRecommandation : ${f.recommendation}\n\nPreuve : ${f.evidence}`).join("\n\n");
  const sectionsText = sections.map(s => `## ${s.title}\n\n${s.paragraphs.join("\n\n")}${s.table ? `\n\n| ${s.table.headers.join(" | ")} |\n| ${s.table.headers.map(() => "---").join(" | ")} |\n${s.table.rows.map(r => `| ${r.join(" | ")} |`).join("\n")}` : ""}${s.bullets ? `\n\n${s.bullets.map(b => `- ${b}`).join("\n")}` : ""}`).join("\n\n");
  return `# ${auditTitle}\n\nAnalyse CTO · ${auditDate}\n\n${auditSummary}\n\n## Constats prioritaires\n\nP0 : avant utilisation réelle du parcours. P1 : avant raccordement fiable.\n\n${findingsText}\n\n${sectionsText}\n\n## Références techniques\n\n${technicalSources.map(s => `- [${s.title}](${s.url}) — ${s.claim}`).join("\n")}\n`;
}
