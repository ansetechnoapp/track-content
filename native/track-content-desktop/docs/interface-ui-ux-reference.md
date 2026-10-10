# Référence UI/UX — Track Content Desktop

**Public :** designer UI/UX, directeur technique (CTO), responsable de génération des maquettes.

**État du document :** relevé initial du 3 octobre 2026, complété par les décisions et observations ciblées jusqu’au 10 octobre 2026.
**Produit visé :** application Windows native Track Content Desktop, prototype Rust + eframe/egui.

**Correction ciblée du 10 octobre 2026:** l’en-tête Accueil réserve explicitement la largeur du bouton « Créer un plan agent »; sous 900 points utiles, il passe sous le titre et l’aide. Le chevauchement est visible dans la vidéo utilisateur puis dans le diagnostic du build précédent. [Maquette et correspondance avant code](../../../design/native-desktop-mockups/resize-fix-2026-10-10/README.md), [preuves de correction native et tests](../../../memory/2026-10-10/desktop-cef-white-render.md). La fixture native est sans projet; l’état actif est couvert par le test de disposition, pas par un clic métier live.

**Direction et état d’implémentation :** le [plan Desktop à deux interfaces](desktop-hybrid-plan.md) distingue l’application native et sa WebView `/tools`. Après le retour utilisateur, v1 à v4 ont été rejetées comme trop proches. V5 propose 37 états natifs, dont les 18 modules et les variantes de dock. La refonte native a commencé : shell, tiroir Bibliothèque, accueil et plusieurs modules ont été restructurés, puis comparés à des captures de diagnostic. Cette refonte reste incomplète; les pages métier React `/tools` sont explicitement exclues à la demande de l’utilisateur. Le shell natif « Outils web », la WebView2 et les docks restent inclus. Les nouvelles propositions doivent s’écarter clairement de la géométrie actuelle et rester liées à leurs captures fraîches. Voir [v5](../../../design/native-desktop-mockups/refonte-2026-10-08/v5-focus-workspace/README.md), la [reprise v5.1 Voix](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.1-audited-workspaces/README.md) et l’[audit comparatif](../../../design/native-desktop-mockups/refonte-2026-10-08/COMPARISON-AUDIT.md).

**Dernières reprises : v5.26 — proposition Vectorize; v5.25 — Compilation rapide; v5.24 — Opérations et résultats.** Les captures Vectorize actives et sans projet comparent le build courant à une nouvelle composition en atelier de ressources, grande zone d’aperçu et inspecteur; voir [la proposition v5.26](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.26-vectorize-canvas-workspace/README.md) et ses [notes de correspondance](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.26-vectorize-canvas-workspace/implementation-notes.md). L’implémentation de cette proposition reste à faire. Compilation rapide réorganise la garde projectless et l’état actif sans rapport; le [manifeste v5.25](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-compilation-current-v525-manifest.json) distingue les captures avant/après. Le parcours après inspection reste à reprendre. Le journal natif unifié et son inspecteur adaptatif sont implémentés dans [l’écran Opérations](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.20-operations-desk/README.md); les captures [actif vide après](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/history-current-v524-active-empty-final.png) et [projectless après](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/history-current-v524-projectless-final.png) figurent dans le [manifeste v5.24](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/history-current-v524-manifest.json). Les fixtures sont synthétiques; aucune commande ni lecture média n’a été lancée. React `/tools` reste exclu; le shell natif Outils web, WebView2 et docks restent inclus.

L’implémentation v5.24 regroupe plans, scripts, opérations et artefacts dans un journal filtrable et un inspecteur. Les contrôles de détail sont conservés; les aperçus utilisent encore les destinations natives existantes, et l’espace média dédié montré dans la maquette reste à réaliser. Le [rapport code–capture–maquette](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.20-operations-desk/implementation-notes.md) détaille les actions et limites vérifiées. La tranche précédente v5.19 documente le registre et l’import dans son [dossier complet](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.19-project-control/README.md).

## Refonte de toutes les interfaces — 8 octobre 2026

**État après comparaison utilisateur :** v1 à v4 ne sont pas des références d’implémentation. Les captures du 8 octobre confirment que v3 et v4 conservaient les mêmes bandes, le même ensemble rail/catalogue/canvas et la même place des docks; l’accueil v4 réordonnait surtout les blocs. L’utilisateur a jugé le résultat trop proche de l’existant. Le rapport [COMPARISON-AUDIT.md](../../../design/native-desktop-mockups/refonte-2026-10-08/COMPARISON-AUDIT.md) consigne ce retour et la comparaison v5.

**Proposition v5 — Focused Workspace :** [37 maquettes natives](../../../design/native-desktop-mockups/refonte-2026-10-08/v5-focus-workspace/README.md) fusionnent menus et onglets, maintiennent les destinations dans le rail natif et ouvrent le catalogue depuis un tiroir « Bibliothèque ». L’accueil s’appuie sur les données réelles de la capture; les états de dock restent séparés. Outils web garde son mode sans rail; Terminal reste docké à droite et le dock inférieur s’arrête au bord du panneau droit. La comparaison code/maquette est en cours sur toutes les pages; une capture de diagnostic ne vaut pas validation d’un parcours avec projet actif.

La demande actuelle couvre le logiciel natif complet, avec son shell « Outils web », la WebView locale et les docks; elle exclut les pages métier React `/tools`. La [galerie native et web](../../../design/native-desktop-mockups/refonte-2026-10-08/GALLERY.md) est une exploration archivée et rejetée; ses images ne sont pas les maquettes page par page validées. L’[audit de comparaison](../../../design/native-desktop-mockups/refonte-2026-10-08/COMPARISON-AUDIT.md) relève les écarts et suspend la référence d’implémentation jusqu’à sa reprise fidèle. La [spécification initiale](../../../design/native-desktop-mockups/refonte-2026-10-08/implementation-spec.md) reste informative et ne déverrouille pas le code UI. `/studio` reste hors périmètre selon la décision du dépôt.

La galerie v5 couvre les vues natives et le shell WebView; les pages métier React de `/tools` sont hors périmètre sur demande de l’utilisateur. Les vues natives projet-gated doivent rester fondées sur les contrôles réels et ne pas afficher de faux projet de production. Les captures comparatives du 8 octobre sont conservées dans le dossier temporaire `C:\Users\kevin\AppData\Local\Temp\track-content-native-v5-review-20261008\captures`; elles couvrent des états diagnostiques sans projet actif. La capture de Dossiers et prompts contient les entrées du répertoire local et reste temporaire. Les écrans qui nécessitent un projet réel et les interactions restent à revoir avant de déclarer la refonte achevée.

### Audit du code après première passe — 8 octobre 2026

Le shell natif utilise le nouveau rail d’icônes, une bibliothèque de modules repliable et une zone de travail réorganisée. Plusieurs écrans ont aussi reçu une composition propre à leur tâche : Audacity en étapes, Dossiers en colonnes, Texte dynamique avec aperçu vertical 9:16, comparaison et HyperFrames avec contextes/résultats séparés, et transitions CapCut avec templates et historique côte à côte. Les raccourcis de scripts sont distribués dans une grille responsive. Les actions, gardes projet et confirmations existantes restent attachées à leurs contrôles.

Les captures historiques de diagnostic documentent les états vides et les données de démonstration qu’elles montrent; elles ne prouvent pas les parcours après action, les médias réels ou la navigation WebView2. Compilation rapide dispose maintenant d’une composition dédiée pour ses états projectless et actif sans rapport, tandis que le parcours avec rapport reste à reprendre. Vectorize, Voix et d’autres modules restent en cours de refonte. Les pages métier React de `/tools` n’ont pas été modifiées. Le build natif avec `gui-diagnostics` passe; aucun test n’a été lancé.

**Contexte projet sans données — 8 octobre 2026 :** Classification des médias, Motion Studio et Compilation rapide présentent maintenant une seule carte d’état lorsqu’aucun projet valide n’est sélectionné; les métadonnées et le message de contexte ne sont plus répétés. Classification vérifie la présence du projet dans le catalogue avant de montrer son inventaire; un identifiant périmé mène au même état de contexte requis. Dans Compilation rapide, `Inspecter le draft et ses médias` et `Actualiser l’inspection` restent désactivés tant que le projet, le `draftId` et le titre CapCut exact ne satisfont pas les gardes de `start_compilation_action`. Les captures du build correspondant, 1280 × 820, thème clair Auto, sont conservées temporairement dans `%TEMP%\track-content-native-context-consolidation-20261008\media\media.png`, `motion\motion.png` et `compilation\compilation.png`. Les manifestes signalent la fixture diagnostique sans projet, `fixtureRevisionUnchanged: true` et `actionParityTested: false`; les parcours avec projet lié restent à vérifier. Le build `gui-diagnostics` passe après ce changement. Aucun test n’a été exécuté.

### Reprise fidèle du shell — 8 octobre 2026

La galerie [source-faithful-v2](../../../design/native-desktop-mockups/refonte-2026-10-08/source-faithful-v2/README.md) contient huit propositions PNG et SVG : accueil avec le projet actif de la capture utilisateur, navigateur docké puis agrandi, Terminal à droite puis en bas, Ports, infobulle `Projets` du rail, récupération `/tools` avec le WebView local indisponible et le profil de production « Explication de données ». Les commandes et le projet de l’accueil correspondent à la capture utilisateur; les valeurs dynamiques de ports ont été omises. La comparaison utilisateur conclut que v2 reste trop proche de la géométrie actuelle et ne constitue pas la refonte de zéro demandée; voir le [rapport de comparaison](../../../design/native-desktop-mockups/refonte-2026-10-08/COMPARISON-AUDIT.md). Les captures diagnostiques du build, avec profil Desktop temporaire et registre de projet vide, sont [indexées ici](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/README.md). Elles s’affichent en thème clair Auto; les captures utilisateur montrent le thème sombre sélectionné.

Cette tranche réorganise quelques cartes, mais garde la même ossature trois colonnes, les bandes d’onglets et les panneaux dockés; elle ne répond pas encore au critère de refonte complète. Les couleurs, la hiérarchie et les cartes sont des propositions, pas des changements implémentés. Les destinations natives et les pages métier restent à maquetter dans une architecture visuelle neuve. Le tableau de bord `/tools` et les routes `speech` et `vectorize` ont été observés sur l’instance locale; elles montrent l’absence de projet actif. Le code commun place une garde d’accès avant le corps des outils lorsqu’aucun projet lié n’est sélectionné; seule Dossiers et prompts est projectless. Le corps des 19 outils web n’a donc pas encore de capture correspondante. Le gate reste suspendu et **aucun code UI n’a été modifié**.

La nouvelle proposition conserve les menus `Fichier / Modifier / Affichage / Aide`, les accès `Accueil agents / Projets / Paramètres`, les onglets, le terminal, le navigateur et les commandes existantes. À la correction visuelle du 8 octobre, les destinations du groupe `Travail` passent dans le rail sous ces trois raccourcis, avec leur libellé complet en infobulle accessible; le panneau adjacent devient le catalogue textuel des 18 modules et deux ressources. La surface de travail et le contexte projet reçoivent une hiérarchie distincte. Les pages métier ont des compositions propres à leur tâche; les modules ne sont plus présentés comme une pile de formulaires identiques. `/tools` a une identité, une navigation par mission et des espaces outil dédiés qui restent distincts de la WebView native.

Évidence du build antérieur à la refonte : [accueil](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/home-current.png), [production](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/production-current.png), [Sites et médias](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/sites-current.png), [Paroles et transcription](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/speech-current.png), [récupération de `/tools`](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/tools-recovery-current.png). Ces images diagnostiquent le rendu courant; elles ne prouvent pas la parité de tous les parcours.

**Statut :** les maquettes sont des propositions et les captures de départ sont vérifiées. L’implémentation de l’interface n’a pas encore commencé; le gate maquettes par page précède tout code UI. Les commandes visibles et la disposition responsive doivent être auditées contre leurs propriétaires avant l’implémentation.

**Retour du 4 octobre 2026 et correction source :** les captures reçues montrent que `/tools` était entouré par les onglets, le rail natif et la navigation des modules, ce qui rendait le changement de mode peu visible et encombrait l’espace web. Le code masque maintenant ces éléments dans Outils web, remplace les menus natifs par une barre de mode dédiée et étend la WebView sur la largeur libérée. Une fiche d’attente a été ajoutée avant l’ouverture de la page; les messages d’état ont des couleurs distinctes pour l’information, le succès, l’avertissement et l’erreur. `cargo check`, `cargo build`, le rustfmt ciblé et le diff check passent; le binaire n’a pas été lancé dans la fenêtre Windows, donc la capture jointe décrit toujours l’ancien rendu.

**Retour utilisateur du 3 octobre 2026 :** la proposition visuelle fournie (`03-interface-proposition-utilisateur.png`) est jugée peu jolie et peu professionnelle. Son apparence est à retravailler; la capture sert d’inventaire de contenu et de navigation, sans direction stylistique encore approuvée. Conserver les éléments de shell déjà demandés — menu supérieur, onglets, rail Accueil / Projet / Paramètres — et revoir la composition, la typographie, les couleurs, les espacements et les priorités d’action.

**État du code — 3 octobre 2026 :** `src/app.rs` contient trois onglets fermables pour Accueil, Projets et Nouvelle production, un rail Accueil / Projet / Paramètres et un accueil organisé autour du projet actif, des plans, des exécutions et des reprises. Les onglets naviguent entre des écrans existants et partagent le projectId actif; ils n’isolent pas de contextes projet. Les menus déroulants Fichier / Modifier / Affichage / Aide ouvrent les destinations existantes, copient les identifiants de contexte, effacent les recherches, actualisent l’historique ou ferment l’application. Paramètres affiche la densité Standard/Compact persistée, les identifiants actifs copiables, le chemin local copiable/ouvrable et la version. `Effacer les recherches` vide les huit champs de recherche. Le catalogue des modules reste dans le panneau latéral. Le dernier relevé de tests Rust (170 réussis, 0 échec, 1 test D1 réel ignoré) précède le correctif ajoutant les deux derniers champs à cette action : ce dernier état a été relu statiquement, mais n’a pas encore été recompilé ni retesté. Le rendu en fenêtre, le smoke du paquet et la parité métier restent à valider.

**Mise à jour ciblée — 8 octobre 2026 :** la capture utilisateur du terminal montre le bandeau avec `En bas`, `À droite`, `Effacer`, `Arrêter` et `Masquer`. Dans le code courant, les deux commandes de position sont retirées de ce bandeau; le choix `Position du terminal` reste dans Paramètres. `Effacer`, `Démarrer` (session arrêtée), `Arrêter` (session active) et `Masquer` sont affichés en icônes seules avec leur libellé dans une infobulle au survol. Masquer ne termine pas la session. La capture reçue documente l’ancien rendu; aucune capture de fenêtre après ce changement n’a été observée.

**Mise à jour ciblée — rail de navigation — 8 octobre 2026 :** l’utilisateur demande de ne garder que les icônes dans le rail gauche et de lire les noms au survol. Le code source conserve les sept destinations et leur ordre; `rail_button` présente maintenant une cible de 48 × 48 points, l’icône centrée, le libellé en infobulle, le nom accessible du bouton et un contour au focus clavier. `Outils web` n’expose pas le détail de route `/tools`. Le panneau voisin, ses destinations textuelles et son catalogue restent inchangés. La maquette [`navigation-rail-icons.svg`](../../../design/native-desktop-mockups/refonte-2026-10-08/native/navigation-rail-icons.svg) reprend la capture de l’accueil avec l’infobulle `Projets`; cette image est une proposition composite, pas une capture après modification. Le rendu en fenêtre Windows reste à vérifier.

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

**État courant :** le rail donne accès à Accueil agents, Projets, Importer les projets, Nouvelle production, Opérations et résultats, Outils web et Paramètres. Il affiche uniquement les icônes; leurs noms apparaissent dans les infobulles au survol et sont exposés comme noms accessibles des boutons. Les destinations, le clic de navigation et l’état sélectionné sont conservés. L’entrée Sites et médias a été retirée du rail; son écran et son workspace restent présents. Le panneau adjacent reste textuel. Le menu `+` du panneau droit propose aussi **Ouvrir une image ou une vidéo…** : l’onglet **Média** affiche les images locales PNG, JPG, WEBP et BMP et lit les vidéos courantes avec les contrôles FFmpeg. Paramètres ouvre son écran. La préférence de densité est stockée sous `app_settings.ui_density`; le contexte actif peut être copié et le dossier local `%USERPROFILE%\.track-content\TrackContent\Desktop` peut être copié ou ouvert dans l’Explorateur. L’écran présente aussi la version du logiciel. La bibliothèque de projets s’ouvre dans la zone principale. Les tâches s’affichent sur l’accueil et les plans; les fichiers de sortie sont accessibles dans les écrans de résultats ou de module. Il n’existe ni chat ni liste globale de fichiers récents.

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
| **Nouvelle production** | Choisir parmi neuf profils; voir famille, approche, règle de ressources et description; renseigner titre, résultat attendu et sources requises/facultatives; construire le plan; voir tâches, état, reprendre les contrôles locaux, copier JSON | Transformer un brief en plan versionné; les dépendances et les statuts sont visibles avant la reprise. L’index initial est `Explication de données`, car `catalog.rs` trie les profils par titre. |
| **Opérations et résultats** | Recherche et filtres de source/statut; journal unifié des plans, scripts, opérations et artefacts; inspecteur de l’entrée sélectionnée; actions existantes d’ouverture, détails, copie, export, révélation et prévisualisation selon le type | Retrouver un résultat et ses actions dans un flux chronologique, en gardant la portée native des données. La zone média dédiée est encore à réaliser. |
| **Sites et médias** | Fournisseur, Ouvrir le site, précédent/suivant/recharger (Windows), adresse et Aller; zone WebView; panneau Agent et résultats; état de clé, recherche Images/Vidéos Pexels/Pixabay, terme, file de tâches et résultats | Chercher des médias dans un fournisseur ou consulter le parcours intégré. Les actions d’agent sont uniquement celles du catalogue fermé. |

La nouvelle production propose, dans l’ordre du catalogue trié : **Explication de données**, **Présentation d’un produit ou d’un lieu réel**, **Production hybride**, **Réaction documentée**, **Récit documentaire**, **Récit fictif ou conceptuel**, **Test comparatif**, **Transformation avant / après**, **Tutoriel logiciel**. Le formulaire s’adapte aux sources imposées ou facultatives de chaque recette. Pour `Explication de données`, l’entrée obligatoire est `Fichier de données`; son champ demande un chemin complet et le planner vérifie que le fichier existe.

Dans l’état sans projet, `Construire et enregistrer le plan` reste activé dans le rendu. Au clic, `create_plan` refuse le plan et affiche « Sélectionne d’abord un projet actif dans « Projets » pour lier le plan à son projectId. » Après sélection d’un projet, le titre doit correspondre exactement à son titre, le résultat attendu doit être renseigné et chaque source requise doit être valide. Capture actuelle du profil vide : [production-current-v52.png](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v52.png), binaire `gui-diagnostics`, 1600 × 1000. La variante de refonte proposée est [Nouvelle production v5.2](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.2-audited-production/README.md). Les états erreur, plan chargé, contrôles et revue humaine restent à capturer.

Pour **Capture vidéo source**, la fixture projetless affiche `projectId · aucun projet`, `draftId CapCut · aucune liaison`, la source CapCut désactivée, le mode `Intervalle régulier`, `2.0` secondes, `6` captures par planche et la confirmation de rendu local cochée. `Valider les paramètres` et `Démarrer les captures` sont désactivés; actualisation d’historique, contrôles vidéo et raccourcis natifs restent disponibles. La capture actuelle du binaire est [module-captures-current-v52.png](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-captures-current-v52.png). La première maquette v5 garde trop le même empilement; la proposition réorganisée est [Capture vidéo source v5.3](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.3-audited-captures/README.md). Ses états de source, rapport et exécution restent à capturer.

### Écran Sites et médias : capacités et limites visibles

Dans la WebView2 intégrée, la navigation accepte tout domaine HTTP/HTTPS. CDP reste actif en permanence et les agents pilotent directement la page ouverte; les cinq favoris initiaux sont des raccourcis, pas une allowlist.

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
| Analyse | **Capture vidéo source** | Source depuis le draft CapCut lié (aucun chemin local accepté); intervalles réguliers ou changements de scène; intervalle de 0,1 à 300 s par pas de 0,5 s; 4/6/9 captures par planche; vérifier les paramètres; confirmer le rendu local; précontrôle vidéo; démarrer/annuler; prévisualiser les planches, la timeline et le brief. |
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
- **Plan agent** : recettes versionnées et tâche structurée validée par catalogue; CDP reste disponible sur Outils web et seulement en mode médias sur Sites CEF, avec accès direct des agents aux pages HTTP/HTTPS quand `browser cdp` fournit leur endpoint. La CLI native elle-même ne reçoit pas de commande shell libre.
- **Action coûteuse** : dépendances, destination, ressources estimées et verrous avant rendu; confirmation Desktop pour les écritures/rendus concernés; progression et annulation selon les capacités du worker.
- **CapCut** : éditeur final; ne jamais écraser ou déplacer une piste existante; les écritures append-only et les opérations sensibles doivent être précontrôlées, sauvegardées et vérifiables.
- **Sites** : BrowserView CEF Chrome style enfant natif, endpoint CDP uniquement en mode médias; l’état de connexion manuelle n’est pas exposé aux agents. La navigation HTTP/HTTPS accepte tout domaine et les cinq favoris initiaux restent des raccourcis. La compatibilité des extensions et la saisie dans la fenêtre restent à qualifier. Les adaptateurs métier Pexels/Pixabay par API restent distincts.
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

## Audit ciblé — Sites et favoris — 8 octobre 2026

Dans Sites et médias, la barre conserve les cinq favoris initiaux et sépare le fournisseur choisi pour les actions d’agent de l’adresse du navigateur. Les navigations utilisateur acceptent les domaines HTTP et HTTPS sans liste d’hôtes; les URL avec identifiants intégrés et les autres schémas restent refusés. Le raccourci `hôte:port` accepte aussi les noms simples comme `localhost:3000` et `intranet:8080`.

Le gestionnaire permet la recherche, l’ajout depuis l’adresse courante, la création, le renommage, l’ouverture, le déplacement, la suppression confirmée et la sauvegarde SQLite. Une erreur de chargement reste maintenant visible jusqu’à une nouvelle tentative explicite; tant que les favoris ne sont pas chargés, leur édition est suspendue pour éviter d’écraser les réglages existants. La navigation Web reste disponible.

Sources : [`src/sites.rs`](../src/sites.rs) et [`src/sites/favorites.rs`](../src/sites/favorites.rs). Capture finale du rendu natif Sites : [sites-corrected.png](../../../work/sites-favorites-audit-2026-10-08/sites-corrected.png). Gestionnaire ouvert avec les cinq favoris persistés dans le profil temporaire : [favorites-manager-corrected.png](../../../work/sites-favorites-audit-2026-10-08/favorites-manager-corrected.png). État d’erreur préparé dans la build `gui-diagnostics` isolée : [favorites-load-error-corrected.png](../../../work/sites-favorites-audit-2026-10-08/favorites-load-error-corrected.png). Ces captures montrent l’interface egui réellement rendue; elles ne valident pas une navigation distante ou une WebView2 ouverte.

## Revue des contextes synthétiques actifs · Voix et Vectorize · 8 octobre 2026

Les captures [Voix](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-voice-active-fixture.png) et [Vectorize](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-vectorize-active-fixture.png) viennent du même exécutable `gui-diagnostics` et de la même taille 1600 × 1000. La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` est synthétique. Le manifeste [active-state-review-manifest.json](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/active-state-review-manifest.json) confirme qu’aucune révision n’a changé; `actionParityTested` reste faux.

| Page | Vérification code → capture | État qui n’est pas prouvé |
|---|---|---|
| Voix | [`voice_ui.rs`](../src/app/voice_ui.rs) : registre en chargement; contexte actif; aucune prise sélectionnée; audition courte vide; langue `auto`, voix `female` (défaut vocal du projet depuis le 9 octobre 2026, valeur `VOICE_TTS_DEFAULT_VOICE`; la capture jointe montre encore `male`, donc l’ancien rendu), profil `natural`; début des réglages visible. Les six réglages et les boutons d’action sont plus bas dans le code mais coupés par la capture. | Aucun précontrôle/rendu TTS, audition enregistrée ou validée, comparatif, synchronisation CapCut ou artefact. La [maquette v5.1](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.1-audited-workspaces/native/voice-active-fixture.png) expose les contrôles confirmés par le code; elle reste une proposition non approuvée pour l’implémentation. |
| Vectorize | [`vectorize_ui.rs`](../src/app/vectorize_ui.rs) : liaison exacte active; `Actualiser les images CapCut` est disponible; profil couleur et prompt vides; aucune photo sélectionnée; les trois boutons de raccourci sont des sélecteurs actifs. | Aucun rapport de lecture, image listée/sélectionnée, aperçu, précontrôle, rendu ou export. Correction de l’erreur de statut v5.1 : les sélecteurs ouvrent les formulaires; les commandes réelles gardent leurs préconditions. La nouvelle composition figure dans [v5.26](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.26-vectorize-canvas-workspace/README.md). |

Cette passe améliore la base de preuve; elle ne déclare pas les 18 modules audités ni la refonte terminée. Le shell natif Outils web reste inclus. Les pages métier React `/tools` restent hors périmètre.

## Proposition v5.4 — Texte dynamique — 8 octobre 2026

La capture du build `gui-diagnostics` [module-dynamic-text-current-v53.png](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-dynamic-text-current-v53.png) a été comparée à `dynamic_text_ui.rs` et `dynamic_text.rs`. Dans l’état vide, `Sous-titre propre` est sélectionné, la qualité est `Aperçu · 540 × 960`, le draft contient 31 caractères, 6 cues et 30 secondes; progression est cochée, l’accent est `#c9f467`, le précontrôle est prêt et les copies SRT/JSON sont disponibles. L’enregistrement et la demande de rendu restent désactivés sans projet. La capture ne valide pas les actions.

La [proposition v5.4](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.4-audited-dynamic-text/native/dynamic-text-editorial-studio.png) abandonne les deux colonnes du code actuel : édition à gauche, scène verticale au centre, inspecteur et sorties à droite. Voir la [correspondance détaillée code–capture–proposition](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.4-audited-dynamic-text/implementation-notes.md). Les états avec projet, artefact et rendu restent à auditer avant une implémentation native.

Les pages métier React `/tools` sont exclues du travail par demande explicite de l’utilisateur. Le shell natif « Outils web », la WebView2 et ses docks restent dans le périmètre.

## Proposition v5.5 — Paroles et transcription — 8 octobre 2026

La capture native [module-speech-current-v54.png](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-speech-current-v54.png) a été vérifiée contre `speech_ui.rs` et `speech.rs`. Sans projet, draft, vidéo ni rapport, la revue est bloquante pour six raisons. La source CapCut peut être actualisée; l’import JSON et les exports restent actifs. Le précontrôle/analyse locale exige une vidéo, l’enregistrement de revue exige un projet et le précontrôle doit être prêt, et la copie CapCut exige le contexte exact, une analyse récente, un mediaId et son SHA-256.

La [proposition v5.5](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.5-audited-speech/native/speech-review-desk.png) remplace les piles de cartes par trois zones distinctes : contexte/source, file de revue et inspecteur d’état/actions. Les six erreurs exactes restent visibles et le tableau sans segment n’invente aucune donnée. La [correspondance code–capture](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.5-audited-speech/implementation-notes.md) distingue les contrôles disponibles et les états qui restent à vérifier.

Les pages métier React `/tools` restent hors périmètre; le shell natif « Outils web », sa WebView2 et ses docks restent inclus.

## Proposition v5.6 — Pipeline audio Audacity — 8 octobre 2026

La capture actuelle [module-audio-current-v56.png](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-audio-current-v56.png) a été vérifiée avec `audacity_ui.rs` et l’état correspondant. Aucun projet Desktop, fichier `.aup3`, liaison, statut watcher, prise ou variante n’est sélectionné. `3.7.x` est la version d’adaptateur visible. Les contrôles santé/relecture, actualisation du watcher, arrêt et choix de projet/fichier restent actifs; les actions liées à une piste, prise, approbation ou cible CapCut suivent leurs gardes actuelles.

La [proposition v5.6](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.6-audited-audacity/native/audacity-signal-workbench.png) rompt avec la grille 2×2 de l’existant et de v5 : source, surveillance et décisions sont alignées dans trois zones, puis l’écriture CapCut est isolée en bas. Aucune forme d’onde, prise, piste, variante ou résultat n’est simulé. Voir la [correspondance détaillée](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.6-audited-audacity/implementation-notes.md).

## Proposition v5.7 — Transitions CapCut — 8 octobre 2026

La capture actuelle [`module-capcut-current-v57.png`](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-capcut-current-v57.png) vient du build `gui-diagnostics`, viewport 1600 × 1000. Le code de [`capcut_ui.rs`](../src/app/capcut_ui.rs), [`script_ui.rs`](../src/app/script_ui.rs) et [`tool_catalog.rs`](../src/tool_catalog.rs) confirme : projet et draft absents, garde sur le titre exact, audit désactivé, éditeur sans template sauvegardé, étape initiale `fondu-panneau`, zéro opération et huit commandes natives. Le manifeste indique qu’aucune action n’a été exécutée et que la parité d’action n’a pas été testée.

La [proposition v5.7](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.7-audited-capcut/native/capcut-audit-console.png) rompt avec la disposition v5 en carte de contexte supérieure, deux colonnes et grille de raccourcis. Elle compose la cible, l’audit, l’éditeur de séquences, le sélecteur de commandes et le journal comme cinq espaces distincts. Aucun résultat CapCut n’est inventé. Les états avec liaison exacte, rapport, inspection d’un raccord, template sauvegardé, historique, précontrôle et confirmation restent à auditer avant toute implémentation native. Les pages métier React `/tools` demeurent expressément exclues; seul le shell natif Outils web, sa WebView2 et ses docks sont inclus.

## Proposition v5.8 — Quiz vidéo — 8 octobre 2026

Les captures diagnostiques [sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-quiz-video-current-v58-empty.png) et [avec la fixture synthétique](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-quiz-video-current-v58-active.png) ont été vérifiées avec `quiz_video_ui.rs`, `quiz_video.rs` et les commandes natives du registre. La fixture active charge le brouillon par défaut Ghana / Mosaïque éclat, 9 secondes et précontrôle prêt. Aucun champ n’a été modifié; il n’y a aucun média ni résultat réel dans le profil temporaire.

La [proposition active v5.8](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.8-audited-quiz-video/native/quiz-video-studio.png) remplace le formulaire en colonnes suivi d’un tableau inférieur par un studio éditorial : script à gauche, structure 9:16 et neuf repères au centre, validation/sorties/actions à droite. La [garde projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.8-audited-quiz-video/native/quiz-video-needs-project.png) est une composition à part. La scène montre du texte de structure et la palette du template, pas un faux drapeau ou un rendu animé. Les blocs de préflight invalide, rendu, confirmation, annulation, résultat et lecture vidéo restent à auditer. Les pages métier React `/tools` demeurent exclues; le shell natif Outils web et ses docks restent inclus.

## Proposition v5.9 — Animation des captures CapCut — 8 octobre 2026

Les captures [projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-frame-animation-current-v59-empty.png), [active avec dock Contexte](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-frame-animation-current-v59-active.png) et [active avec dock replié](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-frame-animation-current-v59-active-context-hidden.png) sont issues du même build natif `gui-diagnostics`, en 1600 × 1000. Le projet actif `gui-fixture`, le draft `GUI-FIXTURE-DRAFT` et leurs titres sont synthétiques; le draft n’apporte aucun média. Le profil de diagnostic conserve la révision 1 et zéro run/tâche. Le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-frame-animation-current-v59-manifest.json) marque `actionParityTested: false`.

Le code de [`frame_animation_ui.rs`](../src/app/frame_animation_ui.rs), [`frame_animation.rs`](../src/frame_animation.rs), [`tool_catalog.rs`](../src/tool_catalog.rs) et `tools/agent-script-registry.mjs` a été comparé aux deux états et aux cinq commandes déclarées. Dans l’état actif, le code sélectionne `Une vidéo`, `Auto · 2 images/s`, 5 secondes, aucun audio; le template initial `Flipbook rapide` utilise `flipbook`, `chronological`, `0.8`, `none`, `cut`, fond `#09090b`, accent `#f8fafc`, espacement 0, 12 images fortes. Sans rapport média, la durée visible est 0,0 s, l’estimation automatique garde le minimum 30 captures, aucun préflight, aperçu, rendu ou reçu d’insertion n’existe. Les états projectless gardent la règle exacte d’un draft et des titres Studio/CapCut identiques.

Le build révèle aussi un problème de visibilité : la grille des commandes déborde à droite et `Rendre l’animation MP4 des captures` est coupé ou hors de la zone de contenu selon la largeur du dock Contexte. La proposition [v5.9 active](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.9-frame-animation-studio/native/frame-animation-active.png) réorganise l’éditeur en trois zones et présente les cinq actions dans une bande dédiée; la [garde projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.9-frame-animation-studio/native/frame-animation-needs-project.png) a une composition séparée. Le statut d’adaptateur reste partiel. La [correspondance détaillée](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.9-frame-animation-studio/implementation-notes.md) précise les options de menu et états conditionnels non capturés. Aucun code Rust ou React n’a été modifié; les pages métier React `/tools` restent hors périmètre.

## Proposition v5.10 — Convertir les légendes CapCut — 8 octobre 2026

Les captures [projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-reuse-current-v510-empty.png) et [active sans run](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-reuse-current-v510-active.png) ont été revues avec `module_router.rs`, `capture_ui.rs`, `tool_catalog.rs`, le registre partagé et le service de conversion. La fixture active utilise `gui-fixture` / `GUI-FIXTURE-DRAFT`, révision 1, sans source média ni opération. Les deux commandes restent distinctes : précontrôle en lecture seule et conversion avec confirmation Desktop. Le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-reuse-current-v510-manifest.json) indique qu’aucune action n’a été exécutée et que la parité d’action n’a pas été testée.

La maquette v5 conserve la pile contextuelle du build, l’inventaire replié, le résultat puis les commandes. La [proposition v5.10 active](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.10-caption-conversion-console/native/caption-conversion-active.png) transforme la page en parcours de conversion avec exigences de précontrôle, rapport et commandes séparés; l’[état projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.10-caption-conversion-console/native/caption-conversion-needs-project.png) conserve les deux avertissements de contexte. Aucun résultat de conversion, sous-titre ou statut de préflight n’est inventé. Les états de rapport, idempotence, sauvegarde, erreurs et reprise restent à auditer dans les [notes détaillées](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.10-caption-conversion-console/implementation-notes.md). React métier `/tools` reste exclu; le shell natif Outils web, WebView2 et docks restent inclus.

## Proposition v5.11 — Assembler Vidéo A + Vidéo B — 8 octobre 2026

Les captures actives et projectless sont archivées dans [build-current](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/README.md) avec leur [manifeste et empreintes](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-comparison-current-v511-manifest.json). La fixture active ne contient que le projet synthétique lié, sans média; la capture courante n’en montre que le haut de la page. La revue code complète relève le modèle par défaut à 18 segments et 61 secondes, les deux fiches source, données et récit, options CapCut, états de blocage et les deux commandes du registre.

Les [quatre vues actives v5.11](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.11-comparison-edit-suite/README.md) répartissent les champs existants entre Sources, Séquence, Données & récit et CapCut & résultats; l’[état sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.11-comparison-edit-suite/native/comparison-needs-project.png) garde la garde exacte du code. Les onglets sont une proposition de regroupement, pas des contrôles actuels. La maquette désactive la prévisualisation vidéo jusqu’à l’import vérifié et corrige le message ambigu sur les durées manquantes; ces écarts sont explicitement documentés. Les états d’import/progression, mesure FFprobe, aperçus, fiche modifiée, historique et résultats restent à auditer. `/tools` React reste exclu.

Les pages React `/tools` sont expressément exclues; le shell Desktop « Outils web », sa WebView2 et ses docks restent inclus.

## Proposition v5.12 — Motion Studio — 8 octobre 2026

Les captures diagnostiques [avec fixture active sans séquence](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-motion-current-v512-active.png) et [sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-motion-current-v512-empty.png) sont archivées avec leur [manifeste et empreintes](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-motion-current-v512-manifest.json). La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` est synthétique, à la révision 1 et sans média, sélection Motion, demande ou résultat. Le thème automatique du profil diagnostique est clair; les propositions reprennent le thème sombre des références utilisateur.

Les [maquettes v5.12](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.12-motion-canvas/README.md) réorganisent Motion en bibliothèque verticale, aperçu central, inspecteur Contenu/Style et bande Montage. La vue « Maison · 5 s pro » reprend les valeurs de `MotionSceneDraft::for_sequence`; elle illustre un preset et ne prétend pas provenir de la fixture capturée. Le painter actuel affiche un cadre 16:9 même pour le draft 9:16; la proposition suit le format. L’ajout au montage devient désactivé sans séquence, car le clic actuel n’effectue alors aucune action. La demande WebM, le préflight et le rendu après confirmation restent distincts. Voir les [notes de comparaison](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.12-motion-canvas/implementation-notes.md). Les pages métier React `/tools` restent hors périmètre; shell natif Outils web, WebView2 et docks restent inclus.

## Proposition v5.13 — Atelier HyperFrames — 8 octobre 2026

La page `motion_templates_screen` est distincte du canvas Motion, mais reste dans le module natif `motion`. Le build courant [`module-motion-templates-current-v513-active.png`](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-motion-templates-current-v513-active.png) et sa garde [projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-motion-templates-current-v513-empty.png) ont été comparés à `capcut_motion_templates_ui.rs`, `motion_templates.rs` et `motion-template-catalog.v1.json`. Le [manifeste v5.13](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-motion-templates-current-v513-manifest.json) confirme la fixture inchangée, zéro run/tâche et aucune action exécutée.

Le catalogue contient 123 entrées (121 classiques, 2 chaînes). Le premier template construit en mémoire un draft `visual-story-chronological` de 30 s, 9:16 et 60 emplacements vides, cadence 2 images/s. Aucune image n’est chargée; le précontrôle local bloque avec deux messages et un avertissement. Sans projet, le code affiche la demande de sélection et retourne avant de construire les réglages ou le catalogue visible.

La [proposition v5.13](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.13-hyperframes-workshop/README.md) remplace la pile scrollable par les vues Catalogue, Modèle, Storyboard et Contrôle & résultats; une sixième composition montre la garde projectless et une autre la chaîne catalogue de 14 étapes. Les onglets et la zone d’état vide sont des propositions; le pipeline n’a pas été exécuté. Les médias, mode Images fournies, fond vidéo, template audio, qualité finale, préflight moteur, rendu et artefacts restent à capturer. Les pages métier React `/tools` sont exclues; le shell natif Outils web, WebView2 et docks restent dans le périmètre.

## Proposition v5.14 — Compilation rapide — 8 octobre 2026

La capture Compilation conservée sous `module-compilation-current-fixture.png` était antérieure à la dernière modification de `compilation_ui.rs`. Les captures fraîches du [code courant projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-compilation-current-v514-empty.png) et de la [fixture liée](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-compilation-current-v514-active.png) proviennent du binaire `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`. Sans projet, la garde est `Projet et brouillon requis` avec `Choisir un projet natif…`; inspection et actualisation sont désactivées. Sur la fixture synthétique `gui-fixture` / `GUI-FIXTURE-DRAFT`, les titres sont égaux, l’inspection est activée et l’actualisation attend un premier rapport. Aucun média, rapport, précontrôle ni ajout n’est présent.

La composition v5.14 a été implémentée pour les deux états capturés : projet absent et projet lié sans rapport. Le [rendu après build](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-compilation-current-v525-active-final.png) présente le projet et sa liaison au-dessus des espaces Inspection/Inventaire; l’[état projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-compilation-current-v525-projectless-final.png) explique la garde et conserve le choix de projet avec les deux actions désactivées. Le [manifeste v5.25](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-compilation-current-v525-manifest.json) documente ces preuves. Les contrôles après chargement d’un rapport ne sont pas encore réorganisés. React `/tools` reste exclu; shell natif Outils web/WebView2/docks inclus.

## Proposition v5.15 — Variations visuelles — 8 octobre 2026

Les captures fraîches [sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-visual-variation-current-v515-empty.png) et [avec liaison synthétique](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-visual-variation-current-v515-active.png) proviennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, à 1600 × 1000. `visual_variation_ui.rs` confirme le message de liaison exacte, l’absence de rapport, la sélection distincte de l’action watcher et les sept commandes. La fixture synthétique n’a aucun média, rapport, reçu, run ou tâche; aucune action n’a été lancée.

La [proposition v5.15](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.15-visual-variation-workbench/native/visual-variation-active-linked-empty.png) réorganise l’écran en deux zones : inventaire et quatre actions de variation à gauche; état persistant et trois actions watcher à droite. La [garde projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.15-visual-variation-workbench/native/visual-variation-needs-exact-link.png) a sa composition propre. La v5 précédente gardait un empilement de cartes et ne séparait pas le watcher du travail média. Aucun média, précontrôle, rendu ou résultat n’est simulé. Voir la [correspondance code–capture–maquette](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.15-visual-variation-workbench/implementation-notes.md) et le [manifeste vérifié](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-visual-variation-current-v515-manifest.json). Les états après rapport, sélection, précontrôle, rendu, append miroir et surveillance restent à auditer. `/tools` React reste exclu; le shell natif Outils web/WebView2/docks est inclus.

## Proposition v5.16 — Classification des médias — 8 octobre 2026

Les captures fraîches [sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-media-current-v516-empty.png) et [avec fixture active sans média](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-media-current-v516-active.png) viennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, à 1600 × 1000. L’état actif est synthétique, révision 1, `media: []`, zéro opération, run ou tâche. La page projectless retourne avant filtres et commandes; elle n’a qu’un bouton `Choisir un projet natif…`.

La [proposition v5.16](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.16-media-catalog-studio/native/media-active-empty-catalog.png) redistribue résumé et workflow, révision, recherche/filtres, registre vide et historique dans plusieurs zones. La [garde projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.16-media-catalog-studio/native/media-needs-project.png) conserve une seule carte de contexte et le contrôle réel. Elle corrige le doublon et le bouton de projet inventé de l’ancienne image v5. Une amélioration reste à proposer au code : désactiver la sauvegarde tant que le catalogue est propre; le comportement actuel retourne simplement `Aucune modification à enregistrer`. Voir la [correspondance détaillée](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.16-media-catalog-studio/implementation-notes.md) et le [manifeste de preuve](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-media-current-v516-manifest.json). Les contrôles de fiche, états après import, erreur, conflit et historique peuplé restent à auditer. React `/tools` demeure exclu; le shell natif Outils web, WebView2 et docks reste dans le périmètre.

## Proposition v5.17 — Dossiers et prompts — 8 octobre 2026

Les captures fraîches [sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-dossiers-current-v517-projectless-clean.png) et [avec fixture active, registre non sélectionné](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-dossiers-current-v517-active-list-clean.png) viennent du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, à 1600 × 1000. Le profil actif contient uniquement la fixture synthétique `gui-fixture` / `GUI-FIXTURE-DRAFT`, titre identique, révision 1 et un faux dossier local; aucun document n’a été sélectionné et aucune commande n’a été lancée. Les racines `project/` sont isolées sous TEMP, sans accès au registre réel du dépôt.

La [proposition v5.17](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.17-dossier-studio/README.md) propose une bibliothèque documentaire en deux panneaux, un espace Import/Création séparé et une variante de conflit `users.md` qui garde la saisie locale. Les composants de lecture, les labels, l’import en lecture seule, l’écriture locale confirmée, les références et le contrôle SHA proviennent de `dossier_ui.rs`, `dossiers.rs` et `tool_catalog.rs`. Le document sélectionné et les contenus de conflit sont des exemples synthétiques, pas des captures du build. Les états de création/import après aperçu, progression, rechargement confirmé et comparaison de révisions restent à revoir avant l’implémentation. La [correspondance code–capture–maquette](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.17-dossier-studio/implementation-notes.md) et le [manifeste avec empreintes](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-dossiers-current-v517-manifest.json) documentent la preuve. `/tools` React reste hors périmètre; le shell natif Outils web/WebView2/docks reste inclus.


## Scripts agents v5.18 — état après implémentation — 9 octobre 2026

La baseline fraîche [avant implémentation](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-before.png) montre la page en deux panneaux et 97 actions disponibles depuis le registre/pont courant. Cette valeur remplace les 95 actions des captures et du manifeste historiques. Fixture active `gui-fixture` / `GUI-FIXTURE-DRAFT`, aucun script lancé.

`script_module_screen` dans [`script_ui.rs`](../src/app/script_ui.rs) affiche maintenant les étapes Catalogue, Précontrôle, Confirmation et Résultats. Le catalogue sépare familles, liste filtrable et fiche; le plan `resolved_inputs` est contrôlé contre l’action, le `projectId` exact lié au plan et les valeurs de contexte avant de démarrer. Les entrées `hidden` sont liées au projectId actif ou à leur défaut de registre et ne sont pas éditables. L’accord d’écriture/rendu est décoché au départ; journaux, recherche/choix d’historique, annulation et aperçu MP4 restent liés aux retours du moteur natif.

Captures après implémentation : [catalogue actif](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-active-final.png), [catalogue projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-projectless-final.png), [catalogue à 980 × 680](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-active-narrow-final.png). Le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-scripts-current-v518-implementation-manifest.json) conserve les empreintes et limites. Aucun plan, accord, run ou rendu n’a été créé; les étapes postérieures au catalogue, les erreurs et la parité d’action restent à valider. Les transitions de page sont immédiates. La route React métier `/tools` n’a pas été modifiée.

## Nouvelle production v5.21 — baseline et état après implémentation

La baseline antérieure [avec fixture synthétique](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-active.png) et [sans projet](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-projectless.png) vient du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, à 1600 × 1000. Profil et racine projet étaient temporaires et synthétiques. Aucun plan, décision humaine, run, tâche, opération ou média n’avait été créé/ouvert.

L’écran natif suit maintenant quatre étapes distinctes : catalogue de neuf recettes, brief et sources, plan existant, revue humaine. Le catalogue combine cartes de sélection et fiche; le brief sépare contexte, résultat attendu et fichiers requis; le DAG se lit par tâches et dépendances. Les étapes Plan/Revue et les décisions respectent le vrai état enregistré. Les validations d’entrée accompagnent la saisie, tandis que `build_plan` vérifie réellement l’existence des sources au moment de la création. Captures vérifiées après implémentation : [catalogue actif](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-active-final.png), [catalogue projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-projectless-final.png), [brief actif](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-brief-active-final.png), [brief projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-brief-projectless-final.png), plus [deux vues étroites](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-active-narrow-final.png) et [brief étroit](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-brief-active-narrow-final.png). Le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/production-current-v521-implementation-manifest.json) donne le SHA du binaire, les empreintes, dimensions et états. Ces captures de diagnostic n’ont créé aucun plan : les rendus du graphe réel et de la revue restent à vérifier sur un plan de fixture. Voir la [description détaillée de l’implémentation](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.21-production-flow/README.md) et les [notes code–capture–maquette](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.21-production-flow/implementation-notes.md).

La page React métier `/tools` reste hors périmètre; la coque native Outils web, sa WebView2 et ses docks restent inclus.

## Paramètres v5.22 · capture courante et comparaison vérifiée · 8 octobre 2026

La capture de diagnostic [Paramètres, état projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/settings-current-v522.png) vient du build `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, à 1600 × 1000. Profil temporaire, racine projet synthétique vide; thème Auto/Windows clair, densité Standard, tiroir des modules et contexte fermés, panneau droit visible, terminal fermé et aucun projet actif. Aucune interaction GUI n’a été activée.

La [maquette v5.22](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.22-verified-preferences/native/settings-current-state-redesigned.png) corrige les écarts de l’ancienne page Paramètres : elle ne propose plus `Terminal à gauche`, garde les quatre cases de disposition, ne montre pas d’ID sans projet et conserve la version, l’information de désinstallation et les actions réelles du dossier local. Le chemin affiché est celui de la fixture temporaire. Voir les [notes détaillées](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.22-verified-preferences/implementation-notes.md) et le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/settings-current-v522-manifest.json). La route React `/tools` reste exclue; la coque Desktop native Outils web/WebView2/docks demeure incluse.


### v5.22 — état après implémentation

L’écran natif Paramètres répartit maintenant ses préférences et son contexte en deux colonnes à partir de 920 points de contenu, puis revient à une colonne sur les vues étroites. Le titre de page et les titres de sections ont été renforcés. Les callbacks et opérations existants sont préservés; le rendu post-build est documenté dans le [manifeste v5.22](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/settings-current-v522-manifest.json). La route React métier `/tools` n’a pas été modifiée.


## Proposition v5.23 — Accueil agents projectless — 8 octobre 2026

La capture actuelle [Accueil projectless](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/home-current-v523-projectless.png) provient du build `gui-diagnostics` SHA-256 `25dc05e30e6712f1ee75dcb18abcf9345b8158e10ce0f33c12666db3df995eaa`, viewport 1600 × 1000. Profil temporaire isolé et racine projet synthétique vide; métriques zéro; aucune action GUI.

La proposition [v5.23](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.23-agent-control-room/native/home-projectless-control-room.png) conserve les messages de précondition et répartit les quatre compteurs et trois groupes de travail dans un tableau de pilotage. Le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/home-current-v523-manifest.json) compare capture et maquette. La route métier React `/tools` demeure hors périmètre; la coque native et ses docks restent dans le périmètre.

### v5.23 — Accueil natif après implémentation

`home_dashboard_ui.rs` applique la grille à trois panneaux, les quatre tuiles métriques et les états vides documentés dans [la capture post-build](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/home-current-v523-final.png). Les données, commandes et gardes préexistantes sont conservées. À largeur moyenne, Plan et validations partagent la rangée et Exécutions prend la largeur; sur petit écran, les panneaux s’empilent. La capture projectless ne valide pas les parcours d’action ni les états peuplés. Le shell natif Outils web/WebView2/docks reste dans le champ de la refonte; le contenu métier React `/tools` est explicitement exclu.


## Vectorize v5.26 — atelier de sources, aperçu et inspecteur après implémentation — 9 octobre 2026

Les captures post-build [avec fixture active et liaison synthétique](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-vectorize-current-v526-linked-final.png) et [sans projet actif](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-vectorize-current-v526-projectless-final.png) viennent du build `gui-diagnostics` SHA-256 `c54f58fd560cd898a4b5e5efa4bd84dac05d5b4706732ad6b3d8b296d29e916b`, à 1600 × 1000. Trois zones dédiées remplacent l’empilement précédent : bibliothèque des ressources, grande scène centrale, inspecteur avec réglages et sélecteurs. L’état sans média garde son message centré; les colonnes s’alignent. En projectless, la lecture des ressources est désactivée avec sa garde visible.

Le profil, le prompt (limité à 600 unités UTF-16), l’aperçu de source, l’invalidation du précontrôle, les résultats et les artefacts restent raccordés aux états natifs existants. Les trois boutons du registre sont des sélecteurs actifs qui ouvrent des formulaires; ils ne lancent pas le travail. Aucun formulaire, média, précontrôle ou résultat n’a été ouvert dans les captures, et aucune commande n’a été exécutée. Les profils et racines sont synthétiques sous `%TEMP%`; la révision reste inchangée. Le thème `Auto` est clair sur le poste de capture, et l’implémentation suit le réglage adaptatif. Voir les [maquettes](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.26-vectorize-canvas-workspace/README.md), les [notes code–capture–maquette](../../../design/native-desktop-mockups/refonte-2026-10-08/v5.26-vectorize-canvas-workspace/implementation-notes.md) et le [manifeste](../../../design/native-desktop-mockups/refonte-2026-10-08/observations/build-current/module-vectorize-current-v526-manifest.json). La route React `/tools` est laissée intacte; le shell natif Outils web/WebView2/docks reste dans le périmètre global.


## Navigateur intégré — rejet du rattachement Chrome et remplacement CEF — 9 octobre 2026

Périmètre ciblé : onglet **Navigateur** du panneau natif, dans le shell montré par les deux captures utilisateur du 9 octobre (codex-clipboard-2d29d8b4-9cb1-4806-9648-e1699ac96115.png et codex-clipboard-ad21e0f2-637b-4df7-86a0-c0b18277301c.png, sous C:/Users/kevin/AppData/Local/Temp/). Les libellés et états correspondent au build du prototype enfant Chrome : heading Navigateur intégré, Favoris/Google Flow, étoile, Gérer, Ouvrir, précédent/suivant/recharger, adresse/Aller, Activer les médias, Connexion Google, Sélectionner les médias, Importer (0), projet cible et statut. Le mode manuel explique les boutons média désactivés; les fenêtres et barres Chrome supplémentaires appartiennent à l'ancien hôte SetParent, pas à egui. La capture montre marge grise, décalage et découpage; la frappe/copie/collage défectueux sont un retour utilisateur, sans constat automatisé.

La [maquette et sa spécification](../../../design/native-desktop-mockups/sites-browser-2026-10-09/README.md) ont été produites, enregistrées et comparées à ce code et à ces captures **avant** l'édition UI. Tous les contrôles natifs sont conservés; le document du site occupe le rectangle entier sans le cadre et la toolbar Chrome. Le contenu Flow généré est une illustration de disposition, pas une preuve de connexion. Les mentions de moteur et infobulles sont adaptées à CEF; chrome://extensions/ est une destination interne volontaire dans l'adresse existante, sans nouveau bouton.

Implémentation : sites.rs reste la façade du panneau; sites/flow_browser.rs possède le cycle du composant et le contexte projet; embed.rs possède la liaison native; browser-runtime/src/host.rs crée et redimensionne la BrowserView CEF Chrome style via le SDK. Le clavier, l'IME et le presse-papiers restent dans Chromium. Les imports réutilisent le sélecteur, le contrôleur et la persistance natifs. /tools conserve Wry/WebView2. La refonte globale n'est pas reprise par ce travail.

**Revue de code** : l'ancien SetParent/WM_APPCOMMAND est supprimé; les commandes passent par CefBrowser et le navigateur reste une unique BrowserView CEF sans toolbar Chrome. La création attend que le Widget existe; le masquage utilise Window.hide(). La géométrie combine les bornes egui/DIP avec une réconciliation Win32 du HWND enfant, après vérification de son processus et de son parent.

**Correction et validation visuelle du 10 octobre :** la capture utilisateur `codex-clipboard-031530e8-9dac-48b1-b452-c3cb80758465.png` montre Flow décalé sur l’espace principal et le viewport attendu vide. La reproduction sur le binaire précédent a donné les bornes demandées `(84,297,488×515)`, mais le HWND réel restait `(0,0,488×515)` (`placement_verified:false`). La cause confirmée était l’origine HWND laissée à `(0,0)` par le seul appel CEF `Window::set_bounds`.

Le correctif convertit l’échelle egui selon le DPI de la fenêtre, puis repositionne uniquement le HWND CEF dont le PID et le parent sont vérifiés. Après reconstruction, `browser cdp` a mesuré `(84,297,488×515)` des deux côtés et `placement_verified:true`. La capture live du binaire reconstruit est `C:\Users\kevin\AppData\Local\Temp\track-content-flow-after-fix.png`; elle montre Flow dans le viewport de l’écran **Sites et médias**, sans chrome de navigateur en double. Le parcours visuel du navigateur compact dans le dock droit reste à capturer séparément. Ces mesures ne valident pas la saisie, le presse-papiers, la connexion Google, les extensions ou l’import média (`input_live_verified:false`, `google_sign_in_verified:false`).

### Dock Navigateur — déplacement des commandes médias — 10 octobre 2026

La capture utilisateur `codex-clipboard-4c36c6eb-2dde-423e-b02e-dcffcd87f8c0.png` (1919 × 1024, enregistrée à 16:40:36) montre le dock **Navigateur** en mode médias contrôlé. Ses libellés et leur ordre correspondent à `src/sites.rs::compact_browser_ui` et `src/sites/flow_browser/ui.rs`; le binaire natif présent date de 16:36:13. Voir la [maquette et sa spécification](../../../design/native-desktop-mockups/sites-browser-controls-2026-10-10/README.md).

Implémentation : le dock compact place **Sélectionner les médias** puis **Importer (N)** après **Aller**, sur la ligne d’adresse à partir de 520 points egui disponibles. En dessous, les actions médias restent groupées sur la rangée suivante. Le contrôle **Connexion Google** n’apparaît plus dans ce dock; celui du panneau complet **Sites et médias** reste disponible pour préserver le parcours de reconnexion. Le sélecteur, l’import vers le projet cible, le compteur, les états désactivés et les messages sont conservés.

L’audit a repéré et corrigé une régression de hauteur : la ligne d’adresse non contrainte poussait le viewport CEF à 1 px. Le rendu est maintenant encadré par une ligne egui; un test vérifie que le viewport reste visible aux largeurs 260, 520 et 840 points. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --features gui-diagnostics` réussit : 285 réussis et 1 ignoré; les quatre tests ciblés du dock passent aussi. La [capture native initiale](../../../design/native-desktop-mockups/sites-browser-controls-2026-10-10/live-dock-initial.png) montre les commandes déplacées dans le shell reconstruit; la [capture après 240 mouvements](../../../design/native-desktop-mockups/sites-browser-controls-2026-10-10/live-dock-after-resize.png) et le [rapport](../../../work/gui-diagnostics/flow-controls-20261010-4/report.json) confirment `success: true`, contenu CEF visible et zéro frame mal placée. Ces captures utilisent une page loopback et un profil isolé sans compte ni projet; elles valident le rendu et le redimensionnement, pas la connexion Google ni l’import média.
