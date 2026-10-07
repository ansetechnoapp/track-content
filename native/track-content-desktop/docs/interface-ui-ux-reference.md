# Référence UI/UX — Track Content Desktop

**Public :** designer UI/UX, directeur technique (CTO), responsable de génération des maquettes.

**État du document :** relevé du code natif et des captures de diagnostic disponibles au 3 octobre 2026, suivi de recommandations de conception.
**Produit visé :** application Windows native Track Content Desktop, prototype Rust + eframe/egui.

**Direction et état d’implémentation :** le [plan Desktop à deux interfaces](desktop-hybrid-plan.md) conserve le shell natif et ajoute une destination « Outils web » pour `/tools` local intégré. Les sources comportent cette destination, un hôte WebView commun et une protection des brouillons lors du changement de surface; une seule vue est active et Tools/Sites gardent leurs profils distincts. Aucun contrôle visuel de cette nouvelle fenêtre n’est consigné ici : les relevés et captures de code ci-dessous décrivent l’interface antérieure. Les critères et limites sont dans le [rapport de validation](desktop-hybrid-validation.md).

**Retour du 4 octobre 2026 et correction source :** les captures reçues montrent que `/tools` était entouré par les onglets, le rail natif et la navigation des modules, ce qui rendait le changement de mode peu visible et encombrait l’espace web. Le code masque maintenant ces éléments dans Outils web, remplace les menus natifs par une barre de mode dédiée et étend la WebView sur la largeur libérée. Une fiche d’attente a été ajoutée avant l’ouverture de la page; les messages d’état ont des couleurs distinctes pour l’information, le succès, l’avertissement et l’erreur. `cargo check`, `cargo build`, le rustfmt ciblé et le diff check passent; le binaire n’a pas été lancé dans la fenêtre Windows, donc la capture jointe décrit toujours l’ancien rendu.

**Retour utilisateur du 3 octobre 2026 :** la proposition visuelle fournie (`03-interface-proposition-utilisateur.png`) est jugée peu jolie et peu professionnelle. Son apparence est à retravailler; la capture sert d’inventaire de contenu et de navigation, sans direction stylistique encore approuvée. Conserver les éléments de shell déjà demandés — menu supérieur, onglets, rail Accueil / Projet / Paramètres — et revoir la composition, la typographie, les couleurs, les espacements et les priorités d’action.

**État du code — 3 octobre 2026 :** `src/app.rs` contient trois onglets fermables pour Accueil, Projets et Nouvelle production, un rail Accueil / Projet / Paramètres et un accueil organisé autour du projet actif, des plans, des exécutions et des reprises. Les onglets naviguent entre des écrans existants et partagent le projectId actif; ils n’isolent pas de contextes projet. Les menus déroulants Fichier / Modifier / Affichage / Aide ouvrent les destinations existantes, copient les identifiants de contexte, effacent les recherches, actualisent l’historique ou ferment l’application. Paramètres affiche la densité Standard/Compact persistée, les identifiants actifs copiables, le chemin local copiable/ouvrable et la version. `Effacer les recherches` vide les huit champs de recherche. Le catalogue des modules reste dans le panneau latéral. Le dernier relevé de tests Rust (170 réussis, 0 échec, 1 test D1 réel ignoré) précède le correctif ajoutant les deux derniers champs à cette action : ce dernier état a été relu statiquement, mais n’a pas encore été recompilé ni retesté. Le rendu en fenêtre, le smoke du paquet et la parité métier restent à valider.

## Comment lire cette référence

Les marqueurs suivants distinguent les faits de produit des recommandations de présentation :

- **Existant vérifié** : visible dans le code source de l’application.
- **Capture de diagnostic** : rendu pris sur une fixture synthétique, sans média réel ni brouillon CapCut utilisateur. Une capture prouve le rendu de cette version de diagnostic, pas le fonctionnement complet du parcours.
- **Amélioration visuelle** : recommandation de présentation qui conserve les commandes, données et parcours existants.
- **Non validé** : la page ou le parcours apparaît dans le code, mais aucune capture récente ou validation de bout en bout n’est disponible.

La capture utilisée pour une maquette doit être étiquetée par écran et par état (vide, prêt, chargement, erreur, résultat). Ne pas transformer une fixture ou un indicateur d’état en preuve de parité métier.

## Résumé exécutif

Track Content Desktop est un espace de production local. Il aide à choisir un projet, préparer un plan structuré pour un agent, consulter les modules de travail, surveiller les opérations et retrouver leurs résultats. **Décision utilisateur du 3 octobre 2026 : ne pas ajouter de chat pour communiquer avec une IA dans le logiciel.**

Le code courant montre des menus déroulants Fichier / Modifier / Affichage / Aide, une barre d’onglets, un rail étroit, un panneau de navigation, un écran Paramètres et une zone de contenu. Paramètres ne modifie pas les données du projet; il permet de régler la densité de l’interface, de copier le contexte et d’ouvrir le dossier local. Il n’y a ni liste permanente de fichiers récents ni vue de chat. Les projets, modules, tâches et résultats sont répartis entre la navigation, l’accueil et leurs écrans dédiés.

**Direction visuelle du 3 octobre 2026 :** garder ces destinations et raccourcis visibles, puis améliorer leur hiérarchie, leur lisibilité et leur finition. La capture reçue sert de référence de contenu et de structure, pas de direction de marque : revoir ses couleurs, cartes, proportions et densité. Le chat IA reste exclu. Paramètres offre désormais les réglages vérifiés dans le code; son rendu et son ergonomie restent à examiner dans une fenêtre.

Les onglets, le rail, les menus et l’écran Paramètres sont présents dans le code. Les commandes exposées sont limitées aux actions listées dans les sections suivantes; l’apparence, les interactions et la navigation clavier doivent encore être vérifiées dans une fenêtre native.

## 1. Produit et modèle mental

### Ce que l’utilisateur fait

1. Il active un projet local et vérifie son contexte.
2. Il prépare un plan depuis l’un des neuf profils éditoriaux.
3. Il ouvre un module spécialisé pour analyser, préparer, contrôler ou rendre une sortie.
4. Il prévisualise, confirme les actions qui écrivent ou rendent, puis suit le progrès.
5. Il consulte les opérations et artefacts rattachés au projet.

Le montage final demeure dans CapCut. Desktop orchestre les agents et outils locaux; il n’est pas un éditeur vidéo de timeline.

### Objets de travail que l’interface doit nommer sans ambiguïté

| Objet | Sens UX/produit | Présentation recommandée |
|---|---|---|
| Projet Desktop actif | Contexte local sélectionné par `projectId` | Nom du projet, badge `Actif`, `projectId` consultable |
| Brouillon CapCut lié | Projet CapCut local identifié par `draftId`; sa sélection ne crée pas une liaison | `draftId`, titre exact, état de liaison |
| Plan de production | Recette versionnée, brief, sources, tâches et statuts | Carte de plan avec recette, version, projet et avancement |
| Opération | Exécution enregistrée d’un module ou d’un script | Statut textuel, horodatage, action, annulation/reprise si prises en charge |
| Artefact | Fichier local référencé par le reçu et associé à un projet/module | Type, nom, chemin contrôlé, empreinte/statut et action consulter/copier/exporter |
| Précontrôle | Contrôle en lecture seule avant une opération coûteuse ou une écriture | Résumé `Prêt` ou `Bloquant`, raisons formulées et prochaine action |

Les titres Desktop, Studio et CapCut doivent correspondre exactement pour établir ou remplacer une liaison. Un projet actif ne doit jamais être présenté comme « lié » sur la seule base d’un nom semblable ou d’un chemin.

## 2. Relevé initial avant le redesign du 3 octobre 2026

Les descriptions « Existant vérifié » de cette section correspondent au relevé antérieur aux changements de shell et d’accueil du 3 octobre. Elles documentent l’ancien état et ne décrivent pas le code courant. Les recommandations de conception restent à examiner avec une capture du build mis à jour.

### Fenêtre, proportions et organisation

- Titre natif : `Track Content Desktop`.
- Taille initiale dans le prototype : **1280 × 820 points**; minimum : **980 × 680**.
- Relevé antérieur : panneau de navigation à gauche de **236 points**, largeur fixe et non redimensionnable.
- Le reste est un `CentralPanel` unique; les pages ordinaires se déroulent dans cette zone.
- Des bandeaux horizontaux en haut apparaissent pendant certaines opérations d’accès aux artefacts ou d’import des dossiers. Ils affichent progrès, nom de fichier et/ou annulation.
- La page `Sites et médias` divise sa zone centrale entre une WebView intégrée et un panneau de commandes/results.
- Relevé antérieur : la fenêtre native ne construisait pas de barre de menus applicative ni de barre d’onglets. Le cadre et les contrôles Windows sont ceux de la fenêtre native.

### Barre de menus (libellés français)

**Relevé antérieur : aucun menu applicatif.** Le code courant affiche les menus `Fichier`, `Modifier`, `Affichage` et `Aide`. Fichier ouvre Nouvelle production, Projets et import, Importer les projets ou Quitter; Modifier copie les identifiants actifs ou efface les recherches; Affichage ouvre Accueil, Projets, Production, Historique ou Scripts agents; Aide ouvre Paramètres et informations. Ces menus raccourcissent des parcours existants et ne remplacent pas les boutons métier de leurs écrans.

Le shell ajoute `>_ Terminal` à la barre supérieure et `Terminal` dans Affichage (`Ctrl+J`). Le même panneau terminal est accessible depuis l’atelier natif, Sites et `/tools`. Il se place en bas ou à droite, se redimensionne, et peut être masqué sans arrêter la session. Dans `/tools`, la WebView garde sa page dans la zone centrale restante. Le panneau démarre à la demande un shell persistant dans le dépôt détecté (ou `TRACK_CONTENT_WORKSPACE`), transmet les touches en direct et affiche les sorties VT avec leurs couleurs. Le PTY suit le redimensionnement; le collage et le défilement de l’historique sont gérés. Les programmes interactifs utilisant le protocole VT standard peuvent s’afficher dans le panneau. Une session arrêtée reste arrêtée jusqu’à une action explicite ou une nouvelle ouverture; les événements souris du terminal et la sélection/copie de cellules restent à ajouter.

### Barre latérale et panneau actuel

Le shell courant sépare un rail de 76 points du panneau de navigation de 270 points. Le relevé ci-dessous décrit l’ancien panneau avant cette séparation.

1. **En-tête** : `TRACK CONTENT`, sous-titre `Desktop · production locale`.
2. **Destinations principales, dans cet ordre** :
   - `Accueil agents`
   - `Projets et import`
   - `Importer les projets`
   - `Nouvelle production`
   - `Opérations et résultats`
   - `Sites et médias`
3. **Section des outils** : séparateur, libellé `MODULES · /TOOLS`, champ `Rechercher réglage, action…`, bouton d’effacement `×`, compteur de modules/ressources, puis liste défilante.
4. **Ressources Stickman** : affichées sous un séparateur après la liste des modules quand elles correspondent à la recherche.
5. **Pied** : `Rust · egui · SQLite`, puis le nom du projet actif (ou `Aucun projet actif`).

Dans le relevé antérieur, l’écran actif recevait un fond cyan clair et la navigation entière, y compris les modules, occupait les mêmes 236 points. Le shell courant utilise un rail séparé et un panneau de 270 points; les modules et ressources restent dans ce panneau.

**État courant :** le rail affiche Accueil, Projet et Paramètres; Paramètres ouvre son écran. La préférence de densité est stockée sous `app_settings.ui_density`; le contexte actif peut être copié et le dossier local `%LOCALAPPDATA%\TrackContent\Desktop` peut être copié ou ouvert dans l’Explorateur. L’écran présente aussi la version du logiciel. La bibliothèque de projets s’ouvre dans la zone principale. Les tâches s’affichent sur l’accueil et les plans; les fichiers de sortie sont accessibles dans les écrans de résultats ou de module. Il n’existe ni chat ni liste globale de fichiers récents.

### Barre d’onglets

**Relevé antérieur : aucun onglet.** Le shell courant a trois onglets fermables — `Accueil agents`, `Projets et import`, `Nouvelle production` — qui naviguent vers ces écrans existants. L’état du projet reste global à l’application; les onglets ne conservent pas de contexte projet distinct.

La fermeture du dernier onglet réouvre Accueil. Il n’y a pas de garde de fermeture liée à des saisies non sauvegardées; vérifier ce cas si des onglets commencent à porter un état de formulaire propre.

### Zone principale

Les écrans ordinaires suivent généralement cet ordre vertical :

1. Titre de page et phrase de contexte.
2. Carte du contexte projet lorsque le module dépend d’un projet/brouillon.
3. Réglages et formulaire, souvent avec commandes alignées dans des rangées.
4. Précontrôle ou aperçu.
5. Commande principale, confirmation et état de progression.
6. Résultat, reçu, historique, actions de copie/téléchargement.

Le motif est présent, mais pas uniformément : certaines pages ouvrent sur un inventaire repliable, d’autres sur le formulaire, et certains formulaires génériques donnent beaucoup de poids visuel égal à leurs contrôles.

### Langue, typographie et visuels observés

- Interface rédigée en français; noms propres et quelques catégories techniques sont conservés (`projectId`, `draftId`, `SHA-256`, `Edge TTS`).
- Les captures montrent un thème clair à fond blanc/gris très pâle, texte gris foncé, séparateurs fins et cartes bordées.
- Les contrôles sont compacts, avec des boutons gris clairs et peu de relief. Les liens textuels occupent une grande part de la navigation.
- Le cyan clair sert à sélectionner une page ou une option. Le code contient des couleurs de statut distinctes pour les thèmes clair et sombre; la prévisualisation média utilise un cadre sombre.
- Les aperçus de Texte dynamique et Quiz vidéo présentent un canevas sombre avec accent lumineux, ce qui distingue clairement la sortie visuelle des formulaires de réglage.
- Aucune bibliothèque d’icônes ou palette de marque complète n’est établie dans `ui_theme.rs`; ne pas inventer de tokens existants à partir des captures.

## 3. Carte des écrans et de leurs commandes

### Destinations principales

| Écran | Options / informations actuellement visibles | Résultat UX attendu |
|---|---|---|
| **Accueil agents** | Contexte actif avec nom, `projectId` et `draftId`; raccourcis vers projets, nouveau plan, exécutions, ressources Stickman, actualisation; plan/tâches, exécutions récentes, échecs à reprendre; catalogue et recherche des modules | Savoir quel projet est actif, quoi reprendre et où aller ensuite. Les cartes du catalogue ouvrent leurs modules. |
| **Projets et import** | Aperçu d’import D1; bouton Actualiser; bibliothèque locale; nom, statut `ACTIF`, `projectId`, révision, source, `draftId` et titre CapCut; action Activer | Sélectionner explicitement un projet et voir si la liaison CapCut est établie. La création de dossiers reste celle du gestionnaire dédié. |
| **Importer les projets** | Choisir un fichier SQLite D1; prévisualiser; compter nouveaux/identiques/checkpoints/conflits/liaisons sûres ou bloquées; inspecter empreinte et lignes de projet; confirmer ou effacer aperçu. Deuxième import : JSON localStorage/IndexedDB, aperçu, limite actuelle 512 Mio, confirmation et reçu | Comprendre les changements avant copie; l’empreinte est revérifiée à la confirmation. L’annulation conserve le fichier source. |
| **Nouvelle production** | Choisir parmi neuf profils; voir famille, approche, règle de ressources et description; renseigner titre, résultat attendu et sources requises/facultatives; construire le plan; voir tâches, état, reprendre les contrôles locaux, copier JSON | Transformer un brief en plan versionné; les dépendances et les statuts sont visibles avant la reprise. |
| **Opérations et résultats** | Recherche par projet, recette, script ou identifiant; filtre de statut; actualiser; colonnes Plans natifs et Scripts agents; opérations/artefacts persistés; ouvrir un plan, détails de run, consulter/ouvrir/copier/exporter les sorties selon le type | Retrouver un résultat avec son contexte et son état, sans confondre fichier sur disque et référence d’artefact. |
| **Sites et médias** | Fournisseur, Ouvrir le site, précédent/suivant/recharger (Windows), adresse et Aller; zone WebView; panneau Agent et résultats; état de clé, recherche Images/Vidéos Pexels/Pixabay, terme, file de tâches et résultats | Chercher des médias dans un fournisseur ou consulter le parcours intégré. Les actions d’agent sont uniquement celles du catalogue fermé. |

La nouvelle production propose les profils suivants : **Tutoriel logiciel**, **Présentation d’un produit ou d’un lieu réel**, **Explication de données**, **Récit fictif ou conceptuel**, **Production hybride**, **Test comparatif**, **Transformation avant / après**, **Récit documentaire**, **Réaction documentée**. Le formulaire s’adapte aux sources imposées ou facultatives de chaque recette.

### Écran Sites et médias : capacités et limites visibles

Les fournisseurs de la liste sont **Meta AI**, **Google Flow**, **Google Vids**, **Pexels** et **Pixabay**. La WebView2 est intégrée à la fenêtre native sur Windows et reste limitée au fournisseur sélectionné.

- **Pexels / Pixabay** : le panneau propose de stocker la clé dans le Gestionnaire d’informations d’identification Windows, de la supprimer, de choisir Images ou Vidéos et d’envoyer une recherche à l’API officielle. Les tâches sont liées au projet actif et passent par le scheduler partagé.
- **Meta AI** : connexion dans la page intégrée; génération et récupération des originaux restent désactivées jusqu’à validation d’un parcours connecté gratuit.
- **Google Flow** : connexion dans la page; génération désactivée jusqu’à validation du projet, du quota gratuit et du téléchargement MP4.
- **Google Vids** : préparation/export désactivés jusqu’à validation du compte et du parcours.
- Navigation utilisateur : une navigation ou un hôte non validé suspend l’automatisation; le panneau affiche cet état. Les redirections tierces non validées sont bloquées.

**Non validé visuellement :** aucune capture Sites n’est présente dans la série de diagnostic consultée. La page est dans le code, mais son rendu WebView2 et ses parcours connectés ne sont pas prouvés par les autres captures.

### 18 modules de production

Le catalogue est triable/recherchable dans la navigation. Chaque page présente son objectif et, selon le module, un contexte de projet, des contrôles, un précontrôle, des commandes natives allowlistées et un historique. La matrice complète des réglages/préconditions/actions/sorties et du niveau de portage est tenue dans [`tool-parity.md`](tool-parity.md); l’autorité d’implémentation est [`src/tool_catalog.rs`](../src/tool_catalog.rs).

| Groupe | Module | Contrôles et parcours à faire apparaître dans les maquettes |
|---|---|---|
| Analyse | **Paroles et transcription** | Source vidéo du brouillon lié; sensibilité prudent/normal/agressif; garder les segments ambigus; fusionner les silences courts; importer un rapport; rechercher et corriger les bornes, texte, décision et contexte visuel; précontrôler; revoir et enregistrer JSON/Markdown; parcours séparé sur une copie vérifiée. |
| Analyse | **Capture vidéo source** | Vidéo liée; intervalles réguliers ou changements de scène; intervalle de 0,1 à 300 s par pas de 0,5 s; 4/6/9 captures par planche; vérifier les paramètres; confirmer le rendu local; précontrôle vidéo; démarrer/annuler; prévisualiser les planches, la timeline et le brief. |
| Audio | **Nettoyage voix off** | Audition Edge TTS courte puis narration complète; texte d’audition jusqu’à 1 500 caractères et narration jusqu’à 20 000; langue, voix, profil; cadence, tonalité, volume, graves, présence, brillance; importer et nettoyer un enregistrement; ouvrir/écouter les variantes et comparer des auditions existantes. |
| Audio | **Pipeline audio Audacity** | Projet/piste Audacity; préflight du chemin, empreinte, version et piste; relier au projet Desktop; démarrer/arrêter et consulter la surveillance; sélectionner un run/fichier; valider une variante/transcription; vérifier et approuver séparément les sorties audio et CapCut. |
| CapCut | **Transitions CapCut** | Brouillon lié; auditer/actualiser; inspecter les raccords et images avant/après; choisir une transition; créer un template de 1 à 24 étapes; importer/exporter JSON; précontrôler puis appliquer, retirer ou restaurer une sauvegarde sous confirmation. |
| CapCut | **Convertir les légendes CapCut** | Précontrôler les marqueurs Pro; vérifier si la conversion existe déjà; examiner le rapport; convertir de façon idempotente; créer une piste distincte de textes standards; revoir l’opération enregistrée. |
| Montage préparatoire | **Assembler Vidéo A + Vidéo B** | Sélectionner/rechercher les sources A/B, audio et intro; comparer métadonnées, prix et hypothèses; choisir le rôle haut/bas et l’un des modèles ou un modèle personnalisé; éditer les segments, bornes, offsets, légendes, CTA, sons et fondus; prévisualiser la timeline; copier/exporter manifeste et plan. |
| Animation | **Motion** | Rechercher dans les 53 séquences Motion; sélectionner une séquence; régler le montage et le canevas; importer/exporter une configuration; distinguer l’éditeur des séquences du workspace de 123 templates HyperFrames; précontrôler et rendre un MP4 approuvé. |
| Animation | **Texte dynamique** | Qualité d’aperçu ou MP4; canevas vertical 9:16/30 fps; template et titre; texte jusqu’à 5 000 caractères / 400 cues; durée; progression; couleur d’accent; zone sûre; aperçu natif, cues synchronisés, SRT/manifeste, précontrôle et demande de rendu. |
| Animation | **Quiz vidéo** | Pays cible (exemples actuels : Ghana, Sénégal, Nigeria); template (mosaïque éclat, scanner national, scoreboard express); titre, accroche, question, trois réponses, réponse correcte, explication et durée; aperçu structurel de neuf étapes; prompts, manifeste et rendu. |
| CapCut | **Animation des captures CapCut** | Choisir des captures du projet lié; sélectionner et régler une animation; précontrôler; voir l’aperçu; préparer une insertion sur une nouvelle piste après contrôles/confirmation. |
| Rendu | **Variations visuelles** | Sélectionner des vidéos du brouillon lié; inspection et rapport; choisir les médias; préparer/rendre les variations image-only; surveiller un watcher miroir persistant; consulter son état et ses sorties; n’ajouter que les pistes miroir admises. |
| Montage préparatoire | **Compilation rapide** | Choisir un template et les plans; ordonner les séquences et réglages; vérifier médias/dépendances/destination et ressources; prévisualiser/valider le manifeste; rendre sous approbation et consulter le résultat. |
| Animation | **HyperFrames** | Choisir une composition documentée; renseigner le manifeste; précontrôler les dépendances locales, le format, les ressources et la destination; lancer/annuler un rendu; lire et exporter MP4/WebM/VTT et rapport lorsque disponibles. |
| Illustration | **Vectoriser une illustration** | Choisir une illustration du brouillon lié; profil/prompt/paramètres; aperçu SVG contrôlé; précontrôle; exporter animation/artefacts et préparer un ajout CapCut append-only. |
| Agents | **Scripts agents** | Rechercher une entrée enregistrée; afficher les paramètres déclarés et sorties; valider/précontrôler et voir le plan résolu; confirmer écriture/rendu; lancer/annuler; suivre progression, journaux, erreurs, historique et résultat. |
| Projets | **Dossiers et prompts** | Voir le projet actif et sa liaison; prévisualiser/créer le dossier complet; prévisualiser/importer les dossiers existants; rechercher et trier par type; consulter index, règles et mémoire; copier/exporter les documents; éditer uniquement `users.md`, sauvegarder, détecter les conflits ou garder la saisie locale. |
| Analyse | **Classification des médias** | Rechercher par nom/ID/chemin/segment/note/traitement; filtres type/origine/classement/détail/surface/traitement; voir le résumé calculé et l’ordre de workflow; inspecter l’inventaire CapCut en lecture seule; enregistrer une révision ou recharger; historique d’opérations. |

Dans toutes les maquettes, afficher un statut de portage comme **état technique secondaire** uniquement. L’inventaire historique indique que les 18 modules n’ont pas encore la parité complète; ne pas dessiner une commande comme opérationnelle si son adaptateur ou sa validation manque. Voir la colonne `native_status` du catalogue et la matrice de parité.

### Ressources Stickman complémentaires

Ces deux pages sont sous les ressources, pas dans le décompte des 18 modules :

- **Stickman · test mouvement** : lecteur de référence, durée/format, prompt maître, neuf poses repères, image de la pose choisie, consigne copiables et exports vidéo/manifeste/image.
- **Stickman · modèle de scène** : choix du preset, prompt de cohérence et aperçu/exports de modèle.

## 4. Motifs et états d’interaction

### Contexte et navigation

- Rendre projet actif et liaison CapCut visibles avant une commande liée à un brouillon.
- Les écrans de module proposent `Changer de projet actif…` lorsque le contexte peut changer.
- Le changement de projet doit effacer les aperçus et résultats visuels appartenant à l’ancien `projectId`.
- Les plans et artefacts se filtrent par identifiant stable, et non par titre seul.

### Précontrôle, action et résultat

Le motif recommandé, cohérent avec les gardes du code :

`Paramètres → Précontrôle → Résumé des écarts/ressources → Confirmation explicite → Progression/annulation → Reçu et artefacts vérifiés`.

Un précontrôle bloquant énumère les conditions manquantes. Il ne doit pas laisser un bouton visuellement actif si l’action n’est pas admissible. Pour les rendus et écritures, présenter les ressources estimées, la destination, le projet concerné, l’effet, la sauvegarde si applicable et l’annulation/reprise réellement disponible. La confirmation Desktop est distincte de la soumission structurée d’une tâche agent.

### Messages et statuts

- Erreur, avertissement et succès utilisent des couleurs différentes; accompagner toujours la couleur d’un libellé et d’une explication.
- En cours : spinner, phase, fichiers/octets ou progression si le moteur les fournit, annulation si prise en charge.
- Après annulation : dire si le résultat partiel est gardé et comment reprendre; ne pas afficher une réussite complète.
- Résultat : nom, type, projet, opération, chemin vérifié et empreinte si disponible; fournir des commandes visibles pour ouvrir, copier ou enregistrer une copie.
- État vide : expliquer la cause et afficher la prochaine action utile, sans carte qui ressemble à une exécution réelle.

## 5. Audit visuel pour le designer

### Points qui aident déjà la compréhension

- Le titre et la phrase de contexte indiquent le but de la page.
- Les cartes `Contexte actif` / `Projet actif` rendent le projectId et le draftId consultables.
- Les imports ont une étape de prévisualisation avant copie; les conflits et empreintes sont explicités.
- Les modules qui manipulent des images/vidéos ont commencé à séparer formulaire clair et aperçu média sombre.
- Le statut actif est écrit en clair, pas indiqué seulement par une couleur.

### Points à résoudre dans les maquettes

1. **Densité de navigation** : 18 modules plus six destinations et deux ressources occupent la même colonne étroite. La recherche aide, mais la catégorie et l’importance ne sont pas assez perceptibles.
2. **Concurrence visuelle des actions** : les boutons de même style n’indiquent pas toujours la commande primaire, la prévisualisation ou l’action destructive.
3. **Grand espace vide** : certains formulaires simples restent en haut à gauche d’une grande zone centrale; prévoir une largeur de lecture contrôlée, sans rétrécir les champs de chemin ou les tableaux.
4. **Écrans très chargés** : Modules, Dossiers, Paroles, Scripts et Opérations ont besoin de sections, colonnes ou panneaux internes hiérarchisés; distinguer le contexte persistant, le formulaire, la sortie et l’historique.
5. **Lisibilité** : plusieurs libellés de captures sont petits et pâles. Définir des tailles et contrastes de texte mesurables; garder les identifiants techniques disponibles sans leur donner la même emphase que l’action utilisateur.
6. **Anciennes captures de l’accueil à revérifier** : `gui-diagnostics-20261002-readable/home.png` et `gui-diagnostics-20261002-home/home.png` n’ont pas la même géométrie. La capture plus récente montre des cartes étroites, du texte fortement replié et des recouvrements. Elle indique un risque de régression/layout ou de capture; ne pas choisir l’une des versions comme maquette de référence avant un nouveau contrôle du build courant.
7. **Historique** : la première série montrait des avertissements rouges superposés. La capture corrigée `gui-diagnostics-20261002-corrected3-history/history.png` est propre et prouve qu’il faut donner des identifiants distincts aux zones scrollables egui.
8. **Sites** : aucun PNG de cette surface intégrée n’est encore répertorié; demander une capture WebView2 du build courant avant de faire une maquette de parité visuelle.

### Audit détaillé de la proposition visuelle reçue

La capture utilisateur est conservée ici : [03-interface-proposition-utilisateur.png](../../../design/native-desktop-mockups/03-interface-proposition-utilisateur.png). Elle mesure environ 1566 × 1004 pixels. Elle montre un accueil avec une barre de menu, trois onglets, un rail d’icônes, un panneau de navigation et un tableau de bord. **Ce n’est pas une capture du build natif courant** : les composants de shell et l’accueil sont maintenant présents dans le code, mais leur rendu natif n’a pas encore été contrôlé. Les textes et états de diagnostic peuvent servir à contrôler le contenu; l’apparence ne vaut pas validation.

| Zone observée | Options et éléments présents dans l’image | Diagnostic visuel et décision de conception |
|---|---|---|
| Barre de fenêtre | Icône et titre `Track Content Desktop`, commandes Windows réduire/agrandir/fermer | Garder la barre native Windows. Elle ne doit pas être confondue avec le menu de l’application. |
| Menu supérieur | La proposition historique montre `File`, `Edit`, `View`, `Help` | Dans cette image, les menus sont fermés et ne définissent aucune commande. Le code courant utilise Fichier / Modifier / Affichage / Aide avec des actions décrites ci-dessus. Le style de la proposition n’est pas approuvé; conserver les actions courantes si une maquette est retravaillée et garder l’interface française cohérente. |
| Onglets | `Accueil agents` (actif), `Projets et import`, `Nouvelle production`; chaque onglet a un `×` | Les onglets ressemblent à des onglets de navigateur et occupent une ligne dédiée. Donner une forme plus sobre et cohérente avec l’application native; renforcer l’onglet actif autrement que par une bande cyan, rendre la cible de fermeture assez grande et définir la fermeture du dernier onglet / les saisies non sauvegardées avant de dessiner ces états. |
| Rail d’icônes | Maison `Accueil`, dossier `Projet`, engrenage `Paramètres` | Les pictogrammes sont reconnaissables, mais les libellés minuscules et l’étroitesse du rail fragilisent l’accès clavier et la lisibilité. Le rail répète l’accès Projet déjà présent dans le panneau. Le code courant rend les trois destinations actives; Paramètres expose densité, contexte et dossier local. Vérifier leur lisibilité, état sélectionné, focus clavier et infobulle dans le build courant. |
| Identité et navigation | `TRACK CONTENT`, `Desktop · production locale`; `Accueil agents`, `Projets et import`, `Importer les projets`, `Nouvelle production`, `Opérations et résultats`, `Sites et médias` | La marque, la navigation et l’annuaire des outils ont le même poids. Les liens se lisent comme une longue liste et l’état actif n’est indiqué que par un aplat cyan clair. Garder tous les écrans, mais séparer visuellement destinations principales et modules, grouper les modules par catégories existantes et limiter les micro-libellés en capitales. |
| Recherche et catalogue latéral | Titre `MODULES · /TOOLS`; champ `Rechercher réglage, action…`; les 18 modules et deux ressources Stickman défilent dans le panneau | `/TOOLS` révèle un détail d’implémentation web et n’est pas utile à l’utilisateur natif. Le champ, sa cible de recherche et les résultats manquent de séparation visuelle. Employer `Modules` ou `Outils de production`, puis conserver la recherche et tous les modules avec une hiérarchie par catégorie. Laisser le défilement de la navigation indépendant de celui de la page. |
| Pied du panneau | `Rust · egui · SQLite`; projet actif `Diagnostic natif — Fixture synthétique` | La pile technique prend la place du contexte utile et expose des détails destinés au CTO. Dans l’interface utilisateur, privilégier le nom et l’état du projet; garder `projectId`, `draftId` et les informations de diagnostic consultables dans un niveau secondaire. Déplacer les détails de pile dans une page technique ou une aide si un besoin produit est confirmé. |
| Titre et contexte de l’accueil | `Espace de production des agents`; phrase d’aide; `Contexte actif`; nom du projet synthétique et IDs | Le titre est lisible, mais la phrase d’aide est très pâle. Le long identifiant technique partage la même ligne que le nom du projet et attire trop l’œil. Mettre le nom du projet et le statut de liaison au premier plan; reléguer les IDs en métadonnées copiables/consultables. Identifier clairement les données fictives de démonstration. |
| Raccourcis | `Projets et import`, `Créer un plan agent`, `Voir les exécutions`, `Consulter les ressources stickman`, `Actualiser le suivi` | Cinq boutons de largeur comparable, alignés sur une ligne, paraissent tous primaires. `Actualiser le suivi` prend autant de place que la création d’un plan; plusieurs accès répètent la navigation latérale. Garder les cinq actions, établir une seule action principale — `Créer un plan agent` — puis présenter les autres comme actions secondaires. Placer l’actualisation près du titre du suivi. |
| Pilotage et états vides | `Plan et tâches`, `Exécutions récentes`, zéro exécution, aucun plan; puis `Échecs et validations à reprendre`, aucun échec | Les cartes sont bordées de la même façon, les états vides sont de simples lignes de texte et les blocs prennent beaucoup de hauteur sans contenu. Le bouton `Préparer un plan agent` duplique `Créer un plan agent`; `Consulter tous les résultats` attire l’attention même sans échec. Représenter chaque vide comme un état calme avec explication et prochaine action, sans faux indicateur ni répétition de CTA. Garder les échecs visibles lorsqu’il y en a. |
| Catalogue dans l’accueil | Champ `Rechercher un module, un réglage ou un moteur…`; cartes de modules à deux colonnes avec description et `Consulter le module` | Les mêmes 18 modules apparaissent dans le panneau latéral puis dans les cartes de l’accueil. Cette duplication, ajoutée aux cinq raccourcis, surcharge la première vue. Préserver l’accès à tous les modules par le panneau et la recherche; utiliser l’accueil pour le projet, la prochaine action, les exécutions et les blocages. Si un catalogue reste sur l’accueil, faire un bloc compact qui conduit vers la liste complète plutôt que répéter toutes les cartes. |
| Couleurs, typographie et cartes | Fond blanc, cartes à contour bleu pâle, textes secondaires bleu-lavande, boutons principalement blancs avec contour bleu vif, grands titres gras foncés | Les couleurs secondaires sont trop faibles face au blanc; le contour bleu répété donne le même accent à presque tous les contrôles. Les cartes semblent être des boîtes juxtaposées, sans niveau de surface ni distinction de priorité. Repartir sur des neutres lisibles, une seule couleur d’action principale, des états sémantiques et moins de contours. Éviter les dégradés décoratifs et les ombres appuyées. |
| Défilement et densité | Une barre de défilement de page à droite et une autre dans la liste des modules | Deux zones de défilement imbriquées rendent le déplacement peu prévisible; plusieurs cartes du catalogue sont tronquées au bord inférieur. Garder un défilement principal dans la page et un seul défilement interne clairement borné pour la navigation, avec un indicateur de continuation visible. Vérifier la fenêtre minimale et le facteur d’échelle Windows. |

#### Priorités de refonte

1. **Hiérarchie d’information :** une action principale; contexte projet lisible; plan, exécutions et blocages organisés; modules accessibles sans apparaître deux fois en pleine taille.
2. **Lisibilité :** contraste mesuré, tailles de texte stables, IDs secondaires, descriptions ni pâles ni minuscules; état actif distinct avec couleur, forme et libellé.
3. **Navigation :** clarifier le rôle du rail par rapport au panneau; regrouper les 18 modules selon leurs catégories actuelles; garder la recherche et les ressources Stickman accessibles.
4. **Rythme et densité :** alignements réguliers, espacements cohérents, cartes moins nombreuses et plus informatives, aucun bouton primaire répété.
5. **Finition :** icônes d’une même famille, zones cliquables confortables, focus clavier visible, infobulles utiles et états de chargement/vide/erreur dessinés.

#### Direction visuelle de travail

Cette palette est une **proposition de maquette**, pas une identité de marque existante : fond `#F5F7FA`, surface `#FFFFFF`, texte principal `#111827`, texte secondaire `#4B5563`, bordure `#E2E8F0`, sélection `#EFF6FF`, action principale `#2563EB`, succès `#0F766E`, avertissement `#B45309`, erreur `#B91C1C`. Confirmer le contraste sur les surfaces réellement utilisées; viser au moins 4,5:1 pour le texte courant. Ne jamais coder un état par la couleur seule.

- **Typographie proposée :** famille système Windows cohérente (Segoe UI ou équivalent), titre de page 26–30 px, intertitre 18–20 px, corps 14–16 px, métadonnées rarement sous 12 px. Ne pas faire des IDs ou d’un libellé uppercase le point focal.
- **Espacement proposé :** grille de 8 px (4 px pour micro-ajustements); marges de page 24–32 px; espaces de section 20–24 px; cartes avec 16–20 px de marge intérieure; aligner champs, titres et actions sur les mêmes colonnes.
- **Actions :** bouton plein pour l’action primaire unique; bouton neutre ou contour discret pour les actions secondaires; style danger réservé à une suppression/annulation irréversible réellement prise en charge. Libeller le bouton avec un verbe et son résultat attendu.
- **Surfaces :** fond légèrement teinté, cartes blanches avec séparation discrète, regroupements par titre et espacement avant d’ajouter une bordure. Éviter l’effet « grille de boîtes bleues ».
- **Icônes :** un seul style de trait et une seule échelle; icône accompagnée de texte pour toute destination permanente. L’illustration ou le graphique ne doit pas être ajouté juste pour combler une zone vide.

#### Composition recommandée de l’accueil

1. En-tête compact : `Espace de production des agents`, description courte et commande d’actualisation secondaire.
2. Contexte actif : nom du projet, état de liaison CapCut; IDs repliés ou copiables. Si aucune liaison n’est confirmée, l’écrire clairement.
3. Action principale visible sans défilement : `Créer un plan agent`. Les accès `Projets et import`, `Voir les exécutions` et `Consulter les ressources stickman` restent présents mais secondaires.
4. Deux colonnes de contenu à largeur cohérente : `Plan et tâches` et `Exécutions récentes`; en dessous, bloc `Échecs et validations à reprendre` qui prend la largeur nécessaire seulement quand il y a des éléments.
5. Ne pas recopier les 18 cartes du catalogue sur l’accueil si la barre latérale les rend déjà accessibles. La recherche et les catégories gardent la couverture fonctionnelle complète.
6. Sur un état vide, afficher une courte explication, un signe graphique discret et une seule prochaine action. Sur un état avec des données, conserver le statut, les dates et les IDs utiles au contrôle.

#### Repères responsive de la maquette

Le shell demandé crée trois colonnes (rail, navigation textuelle, contenu) en plus du menu et des onglets. À 1566 px de large, réserver environ 64–72 px au rail, 240–280 px au panneau et laisser le reste à l’écran actif. Prévoir que le panneau de navigation puisse se replier ou se réduire sans retirer de destination. Tester aussi la fenêtre minimale 980 × 680 points déjà déclarée dans `src/main.rs`, ainsi qu’une échelle Windows de 125 % et 150 %. La capture large ne prouve pas que le shell reste lisible dans ces tailles.

### Références visuelles disponibles

Les images suivantes proviennent des diagnostics du 2 octobre 2026 et utilisent un projet synthétique sans média ni vrai draft. Elles éclairent la structure; elles ne sont pas des captures de la release courante au 3 octobre.

| Surface | Référence | Note |
|---|---|---|
| Accueil, série lisible | [home.png](../gui-diagnostics-20261002-readable/home.png) | Grille catalogue et cartes d’accueil; comparer avec l’autre capture avant décision. |
| Accueil, capture ultérieure | [home.png](../gui-diagnostics-20261002-home/home.png) | Vérifier la géométrie avant de réutiliser. |
| Projets | [projects.png](../gui-diagnostics-20261002-readable/projects.png) | Bibliothèque locale synthétique. |
| Import | [import.png](../gui-diagnostics-20261002-readable/import.png) | État vide; l’aperçu détaillé apparaît après sélection de source. |
| Nouvelle production | [production.png](../gui-diagnostics-20261002-readable/production.png) | Un profil choisi; le formulaire varie par recette. |
| Opérations | [history.png](../gui-diagnostics-20261002-corrected3-history/history.png) | Capture corrigée, historique vide. |
| Paroles | [speech.png](../gui-diagnostics-20261002-readable/speech.png) | État bloquant synthétique; les valeurs d’exemple ne sont pas des données utilisateur. |
| Captures vidéo | [captures.png](../gui-diagnostics-20261002-readable/captures.png) | Source absente, contrôles de capture visibles. |
| Voix | [voice.png](../gui-diagnostics-20261002-readable/voice.png) | Étape audition vide. |
| Audacity | [audio.png](../gui-diagnostics-20261002-readable/audio.png) | Actions et inventaire; pas un run réel. |
| Transitions CapCut | [capcut.png](../gui-diagnostics-20261002-readable/capcut.png) | Template vide et historique vide. |
| Conversion légendes | [reuse.png](../gui-diagnostics-20261002-readable/reuse.png) | Actions préflight/convertir. |
| Comparaison | [comparison.png](../gui-diagnostics-20261002-readable/comparison.png) | Formulaire avec projet synthétique. |
| Motion | [motion.png](../gui-diagnostics-20261002-final-motion/motion.png) | Capture complémentaire après retouche de l’écran. |
| Texte dynamique | [dynamic-text.png](../gui-diagnostics-20261002-final-dynamic-text/dynamic-text.png) | Capture complémentaire avec aperçu vertical sombre. |
| Quiz vidéo | [quiz-video.png](../gui-diagnostics-20261002-final-quiz-video/quiz-video.png) | Capture complémentaire avec aperçu structurel neuf étapes. |
| Animation des captures | [frame-animation.png](../gui-diagnostics-20261002-readable/frame-animation.png) | Capture synthétique. |
| Variations visuelles | [visual-variation.png](../gui-diagnostics-20261002-readable/visual-variation.png) | Capture synthétique. |
| Compilation | [compilation.png](../gui-diagnostics-20261002-readable/compilation.png) | Capture synthétique. |
| HyperFrames | [hyperframes.png](../gui-diagnostics-20261002-readable/hyperframes.png) | Capture synthétique; ressources locales. |
| Vectorisation | [vectorize.png](../gui-diagnostics-20261002-readable/vectorize.png) | Capture synthétique. |
| Scripts agents | [scripts.png](../gui-diagnostics-20261002-readable/scripts.png) | Catalogue/formulaire synthétique. |
| Dossiers et prompts | [dossiers.png](../gui-diagnostics-20261002-readable/dossiers.png) | État vide; référence à un chemin de projet local de diagnostic. |
| Classification média | [media.png](../gui-diagnostics-20261002-readable/media.png) | Projet sans média classé. |
| Stickman · mouvement | [stickman-mocap.png](../gui-diagnostics-20261002-corrected3-stickman-mocap/stickman-mocap.png) | Capture corrigée de la navigation/ressource. |
| Stickman · modèle | [stickman-template.png](../gui-diagnostics-20261002-corrected3-stickman-template/stickman-template.png) | Capture corrigée de la navigation/ressource. |
| Sites et médias | *Pas de capture indexée* | Capture WebView2 requise. |

## 6. Périmètre de la prochaine maquette

Le but de la prochaine passe est de revoir la direction visuelle et de clarifier les parcours, tout en conservant les options métier et les états vérifiés. La capture utilisateur du 3 octobre est une référence de contenu, mais sa présentation est explicitement jugée peu professionnelle. L’image `02-shell-menus-onglets-brouillon.png` est elle aussi une exploration, pas le modèle à recopier. Le shell codé comprend les menus Fichier / Modifier / Affichage / Aide, les onglets d’écrans existants, le rail `Accueil`, `Projet`, `Paramètres` et un écran Paramètres fonctionnel. Les commandes sont documentées dans le code et plus haut dans cette référence; leur rendu et leur usage clavier ne sont pas encore validés dans une fenêtre.

### Structure et contenu

1. **Barre de menus** sous la barre de titre Windows, libellés français `Fichier`, `Modifier`, `Affichage`, `Aide`. Conserver les commandes existantes dans le code et valider leur comportement dans une fenêtre; ne pas inventer d’action supplémentaire.
2. **Barre d’onglets** sous la barre de menus. L’itération actuelle montre trois écrans existants : `Accueil agents` actif, `Projets et import`, `Nouvelle production`.
3. **Rail d’icônes** tout à gauche, avec exactement trois destinations : `Accueil`, `Projet`, `Paramètres`. Aucun chat ni autre icône de navigation.
4. **Panneau textuel adjacent** : reprendre les six destinations, la recherche, les 18 modules et les deux ressources Stickman. Grouper les modules sous leurs catégories actuelles; ne pas afficher la mention interne `/TOOLS`. Le pied donne priorité au projet actif et peut reléguer la pile technique.
5. **Zone principale** : réorganiser l’accueil selon les priorités de la section 5. Conserver les textes, actions, états, compteurs, identifiants et descriptions vérifiés; ne pas inventer de données. Réduire la répétition visuelle entre raccourcis, modules dans la navigation et catalogue de cartes.
6. **Style** : remplacer la palette pâle et les contours bleus répétés par la direction de travail de la section 5, à faire confirmer. Produire une hiérarchie claire entre titre, contexte, action principale, suivi et métadonnées.

### Comportement des onglets du prototype

- Un onglet représente un écran primaire existant : Accueil, Projets ou Nouvelle production. Cliquer dessus affiche l’écran; fermer son onglet retire cet écran de la rangée.
- Une seule occurrence de chacun de ces trois onglets est gardée. Les destinations textuelles et les raccourcis vers un écran primaire le rouvrent au besoin.
- Chaque onglet a un contrôle `×`; fermer le dernier onglet réouvre Accueil.
- L’état du projet reste global à l’application. Les onglets ne restaurent pas de `projectId` par onglet et ne montrent pas plusieurs projets simultanément.
- Les formulaires ne sont pas protégés par un avertissement de fermeture; cette limite est à reconsidérer si un écran primaire commence à conserver une saisie non sauvegardée lors de la navigation.

### Limites des icônes et du menu

- Le rail actuel expose `Accueil`, `Projet`, `Paramètres`; le panneau adjacent conserve les accès textuels et les modules.
- L’entrée `Paramètres` est active. Elle expose la densité Standard/Compact persistée, les identifiants actifs copiables, le chemin du dossier local copiable/ouvrable et la version. Garder les modifications de données du projet hors de cet écran.
- Les menus déroulants sont actifs et exposent les destinations/actions listées dans la section « Barre de menus ». Une capture de diagnostic ne prouve ni leur activation au clic ni la navigation clavier.
- Aucune conversation IA, aucun fichier récent, aucun écran métier ou statut n’est ajouté.

### Composition fidèle de l’accueil

La zone centrale conserve les capacités et états suivants, mais le designer peut les redistribuer pour éviter la densité et les répétitions :

1. `Espace de production des agents` et sa phrase de contexte.
2. `Contexte actif`, projet et identifiants, y compris l’état vide/la commande existante quand aucun projet n’est actif.
3. Les cinq raccourcis/actions : `Projets et import`, `Créer un plan agent`, `Voir les exécutions`, `Consulter les ressources stickman`, `Actualiser le suivi`. `Créer un plan agent` est l’unique action primaire; l’actualisation reste secondaire.
4. `Pilotage agent`, `Plan et tâches`, `Exécutions récentes`, avec les états et commandes existants.
5. `Échecs et validations à reprendre` et `Consulter tous les résultats`.
6. Recherche et accès à l’ensemble des modules. Comme les 18 modules sont dans le panneau, ne pas répéter toute la grille sur l’accueil. `Ressources complémentaires` et `État du portage` peuvent rester plus bas dans la zone défilante s’ils servent une tâche réelle.

N’utiliser que des données de diagnostic identifiées. Ne pas fabriquer d’exécutions, d’échecs, de fichiers ou de médias pour remplir les espaces.

### Prompt maître pour générer une première maquette

Le prompt ci-dessous produit une direction visuelle de départ. Remplacer ensuite toute chaîne déformée par le texte source exact avant la revue. Une image raster générée ne suffit pas à valider le contenu fonctionnel ni les interactions.

```text
Créer une maquette haute fidélité d’une application de bureau Windows native nommée Track Content Desktop, écran Accueil agents, format 16:10, 1600 × 1000 px. C’est un logiciel local d’orchestration de production vidéo pour un utilisateur expert; ce n’est ni un site web dans un navigateur ni un éditeur de timeline. Style sobre, professionnel, calme et précis : fond gris très légèrement bleuté, surfaces blanches, texte anthracite bien contrasté, une seule couleur bleue saturée pour l’action primaire, statuts vert/ambre/rouge discrets et lisibles, typographie de type Segoe UI, alignements nets, grille de 8 px, cartes aérées à bordures fines, pas de dégradé décoratif ni d’ombres fortes.

Shell obligatoire : barre de titre native Windows; juste dessous le menu fermé « Fichier », « Modifier », « Affichage », « Aide »; puis trois onglets « Accueil agents » (actif), « Projets et import », « Nouvelle production ». À gauche, rail vertical avec exactement trois destinations iconifiées et nommées « Accueil », « Projet », « Paramètres ». Paramètres ouvre un écran dédié existant, mais son contenu ne doit pas être dessiné dans la vue Accueil. Les menus disposent des actions décrites dans l’état du code ci-dessus; garder leurs libellés français exacts et ne pas inventer de commandes. À côté, panneau textuel avec la marque « TRACK CONTENT », les destinations existantes « Accueil agents », « Projets et import », « Importer les projets », « Nouvelle production », « Opérations et résultats », « Sites et médias », puis un champ de recherche court et les catégories de modules existantes. Préserver les 18 modules et les deux ressources Stickman comme navigation accessible, mais ne pas essayer d’afficher toute cette longue liste au-dessus de la ligne de flottaison; prévoir son défilement interne. Le texte du champ peut être clarifié en « Rechercher un module ou une ressource… » après vérification du comportement de recherche.

Contenu de l’accueil : titre « Espace de production des agents » et phrase « Prépare les plans, garde le contexte projet visible et retrouve directement chaque module de production. » Carte de contexte marquée comme démonstration : « Diagnostic natif — Fixture synthétique », « projectId gui-fixture », « draftId CapCut : GUI-FIXTURE-DRAFT ». Les identifiants sont des métadonnées secondaires. Montrer une action primaire claire « Créer un plan agent »; les autres actions existantes « Projets et import », « Voir les exécutions », « Consulter les ressources stickman », « Actualiser le suivi » sont secondaires et ne forment pas une rangée de cinq boutons identiques.

Section « Pilotage agent » avec deux cartes de largeur cohérente : « Plan et tâches » indique qu’aucun plan n’est enregistré et propose une seule prochaine action; « Exécutions récentes » indique « 0 exécution(s) de scripts · 0 active(s) », « Aucune exécution de script récente » et « Aucun plan récent sur cet ordinateur ». Section « Échecs et validations à reprendre » indique qu’aucun échec n’est enregistré, sans alerte rouge fictive. Ne pas répéter la grille complète du catalogue de modules dans cette page si le panneau de navigation donne déjà accès à tous les modules.

Priorités : une lecture claire en trois secondes (projet actif, action suivante, problème éventuel); contraste d’au moins 4,5:1 pour le texte courant; corps 14–16 px; titres clairement hiérarchisés; boutons accessibles et distincts selon leur rôle; états vides explicites; une zone de défilement principale. Garder les libellés exacts en français. Aucun chat IA, aucune nouvelle donnée, aucun fichier récent, aucun statut inventé; ne pas afficher les contrôles Paramètres sur l’accueil, mais conserver l’accès à l’écran Paramètres dédié. Aucun aperçu vidéo fictif, aucun panneau de timeline, aucun navigateur.
```

### Prompt réutilisable pour une page de module

Pour chaque module du tableau de la section 3, remplacer les crochets à partir du catalogue et de l’écran existants; ne jamais laisser l’IA inventer un contrôle ou une capacité.

```text
Créer une maquette haute fidélité native Windows pour le module « [nom exact] » de Track Content Desktop. Conserver le shell approuvé : menu, onglets, rail de trois destinations et panneau de navigation. La page doit exposer uniquement les contrôles suivants, dans cet ordre de travail : [contexte projet et liaison] → [réglages réellement présents] → [précontrôle et raisons bloquantes] → [confirmation disponible] → [progression/annulation réellement prises en charge] → [résultats/historique et actions de fichier réellement disponibles].

Utiliser les valeurs d’exemple seulement si elles existent dans une capture de diagnostic, les marquer « démonstration » et garder l’état du projet visible. Aucune commande non raccordée, aucun bouton actif si le précontrôle bloque, aucun faux aperçu, aucune métrique inventée. Séparer nettement les réglages, l’aperçu média, l’historique et les résultats. Respecter la direction visuelle professionnelle de la référence UI/UX. Afficher un état vide et un état prêt; ajouter erreur, chargement, annulation ou résultat seulement si les captures/contrats les documentent.
```

## 7. Références visuelles et statut de revue

![Proposition d’interface fournie par l’utilisateur, conservée pour l’audit](../../../design/native-desktop-mockups/03-interface-proposition-utilisateur.png)

**Statut : apparence à retravailler.** L’utilisateur juge cette proposition peu jolie et peu professionnelle. S’en servir pour retrouver les éléments métier et la composition imaginée, jamais comme une référence de couleurs, de densité ou de finition. Le shell et la nouvelle composition d’accueil sont désormais présents dans le code natif; cette référence ne prouve pas leur rendu visuel et ne les valide pas.

### Première génération

[04-accueil-premiere-generation.png](../../../design/native-desktop-mockups/04-accueil-premiere-generation.png) est le premier brouillon produit à partir du prompt maître de la section 6. **Statut : généré, pas encore revu par l’utilisateur, non intégré au logiciel.** Il améliore la hiérarchie, l’état de démonstration et l’accès aux modules, mais répète encore le CTA de création dans la carte `Plan et tâches`; enlever ce doublon lors d’une prochaine passe. La génération raster a été contrôlée visuellement, mais les textes de l’image doivent toujours être comparés à cette référence avant d’être repris dans une maquette éditable. Le [prompt exact utilisé pour cette génération](../../../design/native-desktop-mockups/README.md) est conservé dans le journal de maquettes.

La [maquette exploratoire du shell](../../../design/native-desktop-mockups/02-shell-menus-onglets-brouillon.png) et son [brief](../../../design/native-desktop-mockups/02-shell-menus-onglets-brief.md) restent accessibles pour comprendre les éléments demandés; leur statut visuel n’est pas une approbation. Le relevé initial, antérieur au code actuel, est conservé pour comparer l’évolution.

### Contrôle de la sortie générée

- Vérifier les quatre menus et leurs actions, la persistance de densité, le chemin local et ses actions copier/ouvrir, les libellés d’onglets et le panneau textuel dans une capture du build courant.
- Comparer le contenu métier, les descriptions et les états à `src/app.rs` et aux fixtures de diagnostic.
- Rejeter toute icône, commande de menu, page ou donnée métier non étayée par le catalogue ou le code.
- Corriger les libellés français déformés par la génération raster avant une intégration UI.
- Vérifier que la page d’accueil distingue l’action primaire, le contexte actif, les exécutions et les blocages; éviter la répétition des 18 modules.
- Vérifier contraste, corps de texte, mise à l’échelle Windows, navigation clavier, focus, tailles des cibles et états vides/chargés/erreurs.
- Garder chaque image sous un statut explicite : brouillon, à revoir, approuvée ou rejetée. La maquette ne définit pas à elle seule les interactions.
## 8. Contrats utiles au CTO

- **Plateforme et pile** : Windows natif; Rust + eframe/egui; le shell comprend un rail, trois onglets primaires, quatre menus déroulants et un écran Paramètres.
- **Écart visuel / code** : les onglets naviguent entre trois écrans existants et partagent le projectId global; fermer le dernier revient à Accueil. Les menus exposent des raccourcis définis dans le code. Paramètres persiste la densité et expose contexte/dossier/version. Le rendu et l’ergonomie du shell restent à vérifier dans le build courant.
- **Fidélité des écrans** : les noms, réglages, actions, capacités, statuts et résultats visibles viennent de `tool_catalog.rs`, `app.rs`, des schémas et de `tool-parity.md`. Un dessin ne rend pas une action disponible; l’état technique doit suivre l’adaptateur et sa validation.
- **Mise à l’échelle** : composer en points egui, pas en pixels de capture uniquement. Vérifier 980 × 680 points, 125 % et 150 % Windows, clavier/focus, zones de défilement et fenêtres redimensionnées avant de figer une composition.
- **Isolation** : données, brouillons, plans et sorties liés par `projectId`; liaison projet CapCut unique par `draftId` et titre exact; refuser les ambiguïtés avant écriture.
- **Persistance** : état et références dans SQLite local; médias sur disque; vérifier les chemins et empreintes avant consultation. Les sorties conservées doivent rester atteignables par l’interface.
- **Plan d’agent** : recettes versionnées et tâche structurée validée par catalogue; la CLI est fermée, les champs inconnus sont refusés, le shell et le JavaScript libres ne sont pas donnés à l’agent.
- **Action coûteuse** : dépendances, destination, ressources estimées et verrous avant rendu; confirmation Desktop pour les écritures/rendus concernés; progression et annulation selon les capacités du worker.
- **CapCut** : éditeur final; ne jamais écraser ou déplacer une piste existante; les écritures append-only et les opérations sensibles doivent être précontrôlées, sauvegardées et vérifiables.
- **Sites** : unique exception de WebView intégrée; WebView2 déjà présent, cinq fournisseurs définis; seuls Pexels/Pixabay ont aujourd’hui les parcours média d’agent par API officielle. Les autres capacités restent désactivées tant qu’elles ne sont pas observées et validées.
- **Ressources** : la réserve RAM/CPU est une garde d’admission fondée sur des estimations. Ne pas transformer les valeurs d’estimation en promesse de consommation réelle.
- **Validation** : la liste des commandes visibles doit venir du catalogue. Ne pas déclarer une parité complète sur la base d’un écran, d’un screenshot ou d’un package smoke; se reporter à [`tool-parity.md`](tool-parity.md).

## 9. Références d’implémentation

| Source | Rôle |
|---|---|
| [`src/app.rs`](../src/app.rs) | Navigation, écrans, formulaires, états, bandeaux et résultats |
| [`src/tool_catalog.rs`](../src/tool_catalog.rs) | IDs, catégories, réglages, précontrôles, actions, sorties et statuts des modules |
| [`src/sites.rs`](../src/sites.rs) | Fournisseurs, WebView, capacités d’agent et panneau Sites |
| [`src/ui_theme.rs`](../src/ui_theme.rs) | Couleurs d’état et aperçu média sombre |
| [`src/main.rs`](../src/main.rs) | Titre et dimensions par défaut/minimales de la fenêtre |
| [`docs/tool-parity.md`](tool-parity.md) | Portage natif, actions présentes et validations restantes |
| [`gui-diagnostics-20261002-readable/snapshots.json`](../gui-diagnostics-20261002-readable/snapshots.json) | Manifeste des surfaces diagnostiquées et tailles des captures |
| [`memory/2026-10-02/native-gui-framebuffer-diagnostics.md`](../../../memory/2026-10-02/native-gui-framebuffer-diagnostics.md) | Cause et correction d’anciens défauts visuels de captures |
