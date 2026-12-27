# Simplification du produit — analyse approfondie et décisions

> **Mise à jour du 22 novembre 2026 :** Outils web reste une application web autonome utilisée dans le navigateur; sa destination Desktop, son panneau et son démarrage intégré sont retirés. Cette décision ne supprime pas la route `/tools`, ses modules ni le catalogue natif indépendant.

Révision 3 — 24 octobre 2026. **Dernière analyse applicable.** Cette révision répond à la demande d’une seconde analyse plus complète après la première correction des accès Média/CapCut. Elle complète et corrige la révision 2 conservée plus bas. Travail documentaire uniquement dans cette passe : aucune suppression de fonction, modification d’interface ou mutation de données.

**Décision directrice : Track Content doit organiser une réalisation vidéo par projet, avec un agent qui prend en charge des tâches et présente des versions à relire. Le catalogue d’outils reste un moyen d’exécution, il ne doit plus définir le parcours principal.** Les priorités sont la préservation du travail, la continuité entre étapes et la clarté des états; les retraits viennent ensuite, action par action.

## Portée et niveau de certitude de la révision 3

Trois audits complémentaires en lecture seule ont examiné le parcours créatif, les doublons natif/web et la fiabilité. L’orchestrateur a relu les frontières déterminantes et corrigé deux généralisations : l’absence d’un module Rust ne rend pas son outil web intégré inaccessible; fermer la fenêtre Desktop ne suffit pas à rendre son endpoint web de session indisponible.

Contrôle réellement exécuté dans cette passe : `node native/track-content-desktop/agent-control.mjs status` → `running:false`, `sessions:[]`. Aucun écran actuel observé, aucun build, rendu ou scénario fonctionnel lancé. Les preuves sont des sources locales inspectées, pas des mesures de stabilité ni de temps perdu. Aucun dossier de production n’a été ouvert ou modifié. Les captures et tests antérieurs gardent leur date et leur portée. Le skill natif autorise l’inventaire statique dans cette situation; aucune maquette déclarée fidèle ni implémentation Rust ne découle de cet audit.

Les **11 tests et le typecheck réussis de la tranche précédente** concernent la politique d’ouverture et les contrats cockpit. Ils ne qualifient ni A→B→A en fenêtre, ni la reprise après panne, ni une production vidéo complète. L’erreur ESLint préexistante du shell reste distincte.

### Corrections du diagnostic précédent

| Sujet | État actuel et conséquence |
|---|---|
| F03/F04, catalogue média bloqué et projet assimilé à CapCut lié | **Corrigés dans les sources** par `toolContextRequirement`, partagé entre shell et cartes. Ne plus les présenter comme défauts ouverts. Qualification en fenêtre restante. [R01] |
| Politique commune des capacités | La correction ne couvre que l’**ouverture d’un outil** (`none/project/capcut`). Elle ne certifie ni le service, ni le moteur, ni une action autorisée. Aucun retrait ne doit reposer sur cette seule fonction. [R01] |
| Moteur PixiJS supposé absent | Renderer, orchestration, contrôle audio/vidéo et publication d’une version existent. Consolider ce chemin au lieu d’en créer un second. La qualité artistique et le build courant restent non qualifiés ici. [R08] |
| Module natif marqué « partiel » | Ce statut n’interdit pas de transférer une action déjà qualifiée, et ne prouve pas sa parité. Examiner l’action, ses données et ses erreurs. [R05] |
| Outil `motion-hyperframes` sans entrée Rust équivalente | Écart d’inventaire : 19 IDs web, 18 modules natifs. Son accès dans `/tools` intégré reste possible; aucun lien utilisateur cassé n’a été établi par cette différence seule. [R05] |
| Reçu inaccessible après fermeture Desktop | Risque conditionnel : si la vérification web/session/D1 échoue, le gestionnaire consulte le périmètre `terminal`. La fermeture de la fenêtre seule ne prouve pas cet échec. [R09] |

## 1. Ce qui fait réellement perdre du temps

Ces frictions sont établies dans les parcours déclarés du code; leur fréquence et leur durée ne sont pas mesurées.

| Réf. | Fait établi / limite précise | Effet sur le travail et décision |
|---|---|---|
| N01 | Le brief affichait le projet actif et demandait aussi un « Titre exact du projet » modifiable; une divergence bloquait le plan. La sauvegarde revalidait le titre. [R02] | **Appliqué en partie dans la tranche native du 24 octobre** : suppression de la saisie redondante et reprise du titre canonique. La revalidation de l’identité reste active; renommer un projet est une opération distincte. |
| N02 | Les entrées fichier/dossier du brief demandent un chemin complet. Le plan en vérifie l’existence. La galerie projet possède des références, mais expose aperçu, ouverture et copie de chemin. [R02/R03] | **Remplacer le copier-coller ordinaire par la sélection d’une source projet**. Garder l’import externe et le chemin dans les options avancées. Enregistrer une référence stable et vérifier le fichier au moment de l’utilisation. |
| N03 | L’écran d’exécution du plan lance les contrôles locaux; les tâches agent sont prises et remises par des commandes distinctes. Une présence dans la conversation ne vaut pas réservation de tâche. [R04/R06] | Ajouter le relais explicite « tâche prête → agent identifié → résultat attendu ». Ne pas faire demander à l’utilisateur de lancer les scripts nécessaires à ce relais. |
| N04 | Les contrats de certaines tâches décrivent un plan de scènes/visuels, pas un fichier vidéo. Soumettre leur JSON ne crée pas une version Studio. La commande de présentation d’un artefact vidéo existe séparément. [R04/R07] | **Relier la remise d’un rendu à la présentation existante**, sans confondre storyboard et vidéo. Afficher « plan prêt », « rendu produit » et « version à relire » séparément. |
| N05 | La revue du plan, les décisions audio web et les commentaires du Studio portent sur des objets différents. [R04/R07/R12] | Garder ces décisions, mais les présenter depuis la tâche et la version concernées. **Retirer toute promesse de validation universelle** d’un seul bouton ou panneau. Une approbation du plan n’approuve pas le montage. |
| N06 | Le premier écran web a été corrigé, mais l’état vide décrit encore projet CapCut/brouillon et titre identique; un projet Desktop sans CapCut reste un cas valide pour plusieurs outils. [R01] | Adapter les explications au contexte contrôlé et à l’action. **Retirer les instructions CapCut universelles**, pas les vérifications propres aux écritures CapCut. |
| N07 | Le catalogue web courant conserve 17 outils hors historique; les groupes sont utiles, mais le catalogue reste l’accès ordinaire. [R01/R05] | Proposer d’abord l’action adaptée au projet et à son étape. Garder le catalogue complet en accès spécialisé et la recherche pour l’agent. Ne pas remplacer 17 cartes par 17 nouveaux onglets. |

## 2. Préserver le travail avant de simplifier les écrans

### Priorité immédiate : le reset porte sur plus que des données temporaires

**Fait source :** `track-production-drafts-v2` contient les magasins `records` et `files`. Le workspace y conserve ses documents et sa file de brouillons; le store d’idées y enregistre aussi les modifications en attente. Le reset cible cette même base et des clés Track Content sans se limiter au projet actif. Le panneau appelle directement le reset, sans précontrôle de file en attente ou de conflit. Un export séparé existe, mais n’est pas un préalable vérifié. [R10]

**Risque, non reproduit :** si des changements ne sont conservés que localement, une suppression effective suivie d’un rechargement peut enlever la copie permettant leur récupération. Le blocage éventuel d’IndexedDB n’est pas une protection suffisante; il est en outre rapporté comme une suppression réussie dans le code actuel. Aucun travail utilisateur n’a été effacé pour tester ce scénario. Ce constat concerne l’effacement du stockage navigateur; le bouton D1 de ce panneau copie seulement une commande et ne l’exécute pas.

**Décision P0 :** retirer le reset de toute présentation comme réparation anodine; séparer nettoyage de données régénérables et effacement du travail local. Avant un effacement réel : établir la portée, les éléments non synchronisés et conflits, fermer/quiescer les écrivains, proposer une sauvegarde récupérable et enregistrer le résultat exact. Ne pas effacer automatiquement pour réparer une panne. Cette précaution doit rester attachée à cette opération destructive, sans ajouter des confirmations aux actions ordinaires.

### Autres risques de stabilité et de reprise

| Réf. | Fait ou risque vérifié dans la frontière citée | Décision et contrôle de fin |
|---|---|---|
| N08 — reçu et propriétaire | `status` résout à nouveau son propriétaire depuis l’endpoint web; en cas d’échec, il consulte `terminal`, y compris pour un run lancé dans l’historique Desktop. Le run n’est pas nécessairement perdu. [R09] | Rendre le reçu réouvrable avec son périmètre durable vérifiable, sans adopter une autre identité ni dépendre d’une fenêtre active. Tester endpoint arrêté, session refusée et D1 indisponible. |
| N09 — journal limité | Le runner tronque les logs à 500 lignes avant persistance; `local-process` borne aussi stdout/stderr. [R11] | Garder une vue courte pour l’interface, signaler la troncature et conserver les preuves complètes nécessaires en artefact. Ne pas charger des journaux illimités dans l’UI. Tester erreur initiale suivie de plus de 500 lignes. |
| N10 — lancement d’enfant | L’inscription du PID enfant au bail est asynchrone après `spawn`; le nettoyage du scheduler se fonde sur les PIDs inscrits vivants. [R11] | **Risque de course**, pas incident observé : le parent peut mourir avant inscription. Une simple attente après `spawn` ne supprime pas toute cette fenêtre. Qualifier supervision/groupe de processus, identité et récupération conservatrice avant d’annoncer l’absence d’enfant orphelin. |
| N11 — reçu live après panne | La prise passe une demande à `running`; sa finalisation dépend du traitement. Une nouvelle session ne rejoue pas les demandes de l’ancienne. [R06] | Conserver le non-rejeu automatique. Ajouter un état explicite « résultat indéterminé / effet à vérifier » pour les sessions mortes, avec méthode de réconciliation. Absence de reçu ne signifie pas absence d’effet. |
| N12 — synchronisation partielle | L’UI de synchronisation marque la relecture réussie sur concordance du nombre de projets et peut afficher des « liaisons à vérifier ». Les cartes possèdent leurs propres blocages. [R13] | Séparer « projection relue » et « liaison vérifiée ». Ce n’est pas une preuve de corruption, mais un succès global peut être mal interprété. Tester compte concordant avec liaison bloquée. |
| N13 — cible implicite | La garde `expected_project_id` du contrôle live reste facultative et le wrapper ne la renseigne pas systématiquement. [R06] | Exiger une cible attendue pour les commandes qui dépendent du projet; conserver les commandes globales explicites. Les écritures gardent leurs validations propres. |

## 3. Arbitrage natif/web : garder les capacités, réduire les accès concurrents

Une interface web intégrée reste une interface web. La présence d’un formulaire Rust, d’un script ou d’une commande CLI ne prouve pas que l’édition, les anciens résultats, l’annulation et les erreurs ont été transférés. Inversement, réutiliser le même script depuis Rust est un choix d’architecture valable; ce n’est pas une raison de réécrire le moteur en Rust.

| Outils existants | Place cible et décision | Ce qui manque avant retrait du chemin web correspondant |
|---|---|---|
| `captures`, `speech`, `media` | **Garder dans Sources**, via le projet et ses médias. Regrouper leur découverte, pas leurs résultats distincts. | Sélection/import de source, parité des classifications/transcriptions, sauvegarde et reprise des anciennes données. |
| `voice`, `audio` | **Garder dans Audio**, avec écoute et décision au même endroit que le résultat. | Comparatifs, validations et effets CapCut doivent survivre au transfert. TTS, nettoyage et Audacity ne sont pas un seul traitement. |
| `capcut`, `reuse` | **Garder comme actions CapCut spécialisées** depuis le montage ou un diagnostic. | Parité par action d’audit, transition, retrait/restauration ou conversion; sauvegarde, approbation liée et ancien historique retrouvable. |
| `comparison`, `compilation` | **Garder comme recettes de montage**, avec une entrée adaptée aux sources. | Édition de paramètres, précontrôle, rendu/ajout, reprise et résultat ancien; un simple script append ne remplace pas le parcours entier. |
| `motion`, `dynamic-text`, `quiz-video` | **Garder les intentions créatives**, consolider sur le moteur officiel. Mettre en retrait les propositions de nouvelle création encore liées au moteur historique. | Qualifier la capacité précise sur PixiJS, timing/audio/texte/export et reprise. Texte dynamique/Quiz web utilisent encore HyperFrames. [R08] |
| `frame-animation`, `visual-variation`, `vectorize` | **Garder en spécialisé**, proposés lorsqu’une source ou un objectif le justifie. | Comparaison des effets et formats; watchers, insertion et SVG ne sont pas interchangeables. |
| `scripts` | **Garder comme infrastructure d’exécution et vue avancée**; l’utilisateur demande un résultat, l’agent choisit la commande déclarée. | Reprise de reçu, journal et annulation communs. Ne pas faire de Scripts une étape manuelle obligatoire de chaque vidéo. |
| `dossiers` | **Garder les notes, plans et retours**, les relier au projet courant. | Couverture des données canoniques et des retours; lecture du registre et import D1 restent des responsabilités différentes. |
| `hyperframes`, `motion-hyperframes` | **Historique/reprise explicite**, hors suggestions ordinaires de nouvelle composition. | Conserver routes, formats et provenance. L’espace HyperFrames Studio par projet demandé par l’utilisateur reste un contrat distinct. |

Les 19 IDs web sont couverts par ce tableau. Aucune suppression complète d’un outil web n’est justifiée par une parité vérifiée dans cette passe. Cela n’empêche pas de qualifier et retirer rapidement **des actions** déjà présentes nativement.

**Premières candidates à qualification pour un accès natif principal :** audit/inspection CapCut en lecture seule; création de planches de captures; consultation/classification du catalogue média. Pour chacune : comparer entrée, sortie, erreur, résultat historique et consommateurs CLI/liens profonds. Une fois cette preuve acquise, remplacer l’accès web ordinaire par une redirection contextualisée; retirer ensuite le code d’interface réellement sans consommateur. Ne pas supprimer le moteur partagé, les presets ou les données avec la carte.

## 4. Interfaces natives : décisions plus précises

Ces arbitrages sont des propositions produit. L’inventaire détaillé et les preuves visuelles restent dans [la référence UI](interface-ui-ux-reference.md). Aucun nouveau nom ou agencement ci-dessous n’est présenté comme livré.

| Surface | Décision de simplification |
|---|---|
| Accueil agents | Garder pour reprendre le travail : projet, tâche en cours, blocage, décision et résultat récent. Réduire les compteurs sans prochaine action et rendre explicite leur portée globale ou projet. |
| Projets et Importer | Garder Projets. **Retirer Importer du rail quotidien** et le proposer comme action avancée dans Projets; préserver aperçu, empreinte, reprise et destination CLI `import`. |
| Nouvelle production | Garder le brief et les recettes. Retirer la ressaisie du titre; connecter les sources et la prise de tâche. Afficher son rôle réel de préparation. |
| Opérations et résultats | Garder la vue agrégée existante; ouvrir une opération depuis sa tâche et sa version. Ne pas ajouter un autre journal universel avant d’avoir relié les identifiants actuels. |
| Modules et Références | Garder leurs capacités en contexte et dans un accès spécialisé. Retirer leur obligation comme étape intermédiaire pour lancer une tâche connue. |
| Studio de montage | Garder comme lieu de création/revue des versions. Réutiliser présentation, commentaires, révisions et publication déjà implémentés. |
| Sites et médias / Navigateur | Garder recherche, acquisition et consultation. Rendre visibles leurs rôles; vérifier le partage de cible/focus avant de retirer la disposition plein écran ou dock. Les favoris Chromium ne deviennent pas un second catalogue média. |
| HyperFrames Studio | Préserver le contrat explicite par projet et clarifier son rôle face au moteur de nouvelles compositions. Ne pas le supprimer sous prétexte qu’un module historique est replié. |
| Outils web | Garder le complément intégré; aucun ajout d’icône au rail. Transférer progressivement les actions qualifiées vers leur entrée principale. |
| Paramètres | Garder configuration, dépendances et maintenance avancée. Retirer ports, resets et détails de runtime du parcours créatif ordinaire. |
| Dock partagé | Garder la conversation et le résultat proches du travail. Regrouper l’accès Journal/Sortie/Ports comme diagnostic, avec contenus séparés. Terminal reste avancé. « Aperçu vidéo » et « Média » ne sont pas fusionnés sur leur seul nom. |

Le shell déclare **13 destinations** et le dock **9 types d’onglets**; leurs combinaisons ne constituent pas autant d’étapes nécessaires. La simplification doit diminuer les changements de contexte et les saisies répétées, pas atteindre un nombre arbitraire d’écrans. [R14]

## 5. Connexions à construire et autorités à conserver

Ne pas créer une nouvelle base « universelle » pour résoudre les divergences. L’identité canonique reste dans `project/`; D1, SQLite, le stockage du runner et celui du Studio conservent leurs responsabilités actuelles. Une projection commune doit porter les références et l’état vérifié de leur synchronisation.

| Liaison | Existant confirmé | Raccord attendu |
|---|---|---|
| Projet → surfaces | Sélecteur, générations natives, pont web versionné et refus des identités incohérentes. | Qualification du build A→B→A, réponse tardive et service absent; afficher la fraîcheur par surface, sans prétendre que tout est synchronisé. |
| Média → brief/montage | Catalogue avec IDs/provenance; téléchargements Sites publiés comme artefacts. | Sélection directe du média et conservation de sa référence dans les entrées de tâche/composition; pas de recopie manuelle obligatoire du chemin. |
| Tâche → exécution | Dépendances, réservation et soumission agent; runner avec paramètres déclarés. | Lier `task_id` à `run_id`, entrées figées, état et sortie; rendre la prise en charge observable. |
| Exécution → version | `editing-studio present` peut présenter un artefact vidéo vérifié; le rendu de composition publie sa version. | Déclencher ou proposer cette présentation depuis le résultat de la tâche; confirmer l’ID de version créé. Ne pas présenter un JSON de plan comme une vidéo. |
| Version → correction | Commentaires et lots/révisions Studio existent. | Retrouver depuis la tâche le commentaire, la version source et la nouvelle version; garder la décision utilisateur sur l’objet exact. |
| Reçu → reprise | Historique durable des runs et demandes live; pas de rejeu aveugle des anciennes sessions. | Retrouver le périmètre sans dépendre d’une session disponible, vérifier l’effet et conserver un état incertain tant que la preuve manque. |

**Contrat proposé pour une tâche créative :** objectif; projet; sources référencées; critères de qualité; agent/responsable; entrées et révision utilisées; progression ou blocage; exécution associée; artefacts; version à relire; décision/correction. Ce contrat est une projection reliant les objets existants, pas une demande de duplication de leurs données.

### Trois parcours à qualifier avant de déclarer le produit simplifié

1. **Créer depuis des sources existantes** : choisir un projet, sélectionner ses médias, préparer un plan, laisser un agent prendre une tâche, produire et présenter une version, recueillir un retour puis corriger. Le contrôle CapCut intervient uniquement lorsqu’une action en dépend.
2. **Créer une vidéo originale** : partir du brief et des contraintes, créer ou rechercher les médias nécessaires, composer avec le moteur officiel, présenter les planches/versions et exporter. L’absence de rush ou de brouillon CapCut ne doit pas imposer un parcours de configuration inutile; les recettes doivent déclarer leurs besoins réels.
3. **Reprendre une réalisation** : retrouver projet et version, lire la provenance et le moteur utilisés, appliquer une correction ciblée et publier une nouvelle version. Une ancienne composition ne doit pas disparaître avec le reclassement d’un outil historique.

Pour chacun, qualifier aussi absence de service, refus d’une écriture, annulation, fermeture et reprise. La fin attendue est un résultat consultable et vérifié dans son projet, pas seulement un processus terminé ou une carte marquée prête.

## 6. Coopération utilisateur–agent et accessibilité

L’utilisateur fixe l’intention, les contraintes créatives et les décisions sur les versions. L’agent prépare les entrées, choisit une capacité disponible, exécute les opérations automatisables, vérifie et présente un résultat. La progression doit distinguer : **demande publiée → tâche prise → exécution → résultat à relire → décision → correction ou livraison**. Un statut bloqué doit fournir cause, dernière preuve et action suivante.

La conversation actuelle conserve les événements, mais affiche les 100 derniers messages sans filtre projet. Une session GUI disponible permet Envoyer sans établir la présence d’un agent consommateur. Prévoir vue projet par défaut, historique global explicite, pagination et accusé de prise en charge attaché à une tâche. Garder les événements anciens. [R06]

Les confirmations doivent rester attachées à leur objet : intention créative, décision sur une version, écriture sensible ou effacement. Ne pas redemander à l’utilisateur l’autorisation d’une opération ordinaire déjà autorisée. Ne pas supprimer l’empreinte, la cible ou le reçu d’une écriture pour gagner un clic.

**Pour l’agent :** découvrir les capacités par action et version de protocole; connaître projet/révision attendus; obtenir un précontrôle structuré; suivre et annuler; retrouver un reçu; distinguer échec, effet incertain et succès vérifié. CDP complète ces API pour les pages; il ne remplace pas les commandes métier disponibles.

**Pour l’humain :** noms, rôles et états accessibles; focus et clavier cohérents entre egui et WebView; lisibilité en petite fenêtre/DPI; erreurs et blocages compréhensibles. Certains helpers d’icônes renseignent `widget_info`, d’autres dessinent leur texte sur un bouton vide; AccessKit n’est pas activé dans les features eframe déclarées. Cela établit une lacune de qualification, pas l’inaccessibilité universelle du logiciel. Tester les contrôles essentiels et les frontières de focus dans le build correspondant. [R14]

## 7. Ordre d’exécution et critères d’acceptation

| Priorité | Lot concret | Résultat vérifiable avant clôture |
|---|---|---|
| P0 | Préserver le travail local et rendre le reset honnête | Sur fixture avec brouillons en attente, le nettoyage ordinaire les préserve; l’effacement explicite possède portée et récupération; succès/blocage/erreur comptés séparément. |
| P1-a | Vérité du contexte et de la prise en charge | Projet, liaison, données chargées et disponibilité distingués; action contextuelle sur mauvaise cible refusée; demande sans consommateur affichée en attente. |
| P1-b | Continuité des sources et des résultats | Projet → source choisie → tâche prise → exécution → artefact → version Studio → commentaire → correction, sans copier-coller de chemin obligatoire. Réutiliser les API existantes. |
| P1-c | Reprise après panne | Run partagé retrouvé sans endpoint disponible avec son périmètre vérifié; reçu live mort explicite; enfant survivant et journaux tronqués traités honnêtement; aucun rejeu d’écriture incertaine. |
| P1-d | Consolider le moteur officiel | Précontrôle, frame à temps arbitraire, audio/export/décodage et annulation sur une révision identifiée; revue visuelle distincte du succès technique. |
| P2-a | Simplifier les accès natifs | Baseline code/capture, maquettes et revue requises; Import déplacé, titre redondant retiré, diagnostic contextualisé; mêmes opérations retrouvables et navigation clavier qualifiée. |
| P2-b | Retraits web action par action | Une fiche de parité par action : ancien lien et ancien résultat repris, erreur/annulation contrôlées, entrée principale unique. Suppression de code seulement après transfert des consommateurs. |

Les P1 peuvent être répartis par frontière de responsabilité; ce tableau n’impose pas une réécriture en série de tous les modules. Les protections urgentes de reprise ne doivent pas attendre une refonte graphique. Les lots L1–L7 de la révision 2 restent des repères historiques; ce tableau affine leur priorité, notamment P0 reset et le raccord sources/tâches/versions.

### Scénarios supplémentaires à ajouter aux A01–A16

| Cas | Situation | Attendu |
|---|---|---|
| A17 | Travail local hors ligne et effacement demandé | Portée et éléments non synchronisés identifiés; pas de perte silencieuse; récupération qualifiée sur fixture. |
| A18 | Run lancé sous périmètre Desktop puis endpoint web/session/D1 indisponible | Reçu retrouvé dans son périmètre d’origine ou indisponibilité explicite; aucune conclusion « run inexistant » issue d’un repli `terminal`. |
| A19 | Erreur initiale puis plus de 500 lignes | Troncature annoncée; preuve initiale retrouvable dans l’artefact de diagnostic prévu. |
| A20 | Arrêt du parent à la frontière spawn/inscription | Enfant vivant identifié et ressources réconciliées; aucun verrou critique libéré à tort ni processus étranger adopté. |
| A21 | Projection relue, liaison restant bloquée | État de projection distinct de la parité; actions dépendantes restent bloquées avec motif précis. |
| A22 | Source téléchargée depuis Sites puis plan/montage | Même référence projet retrouvée et vérifiée, sans saisie répétée du chemin. |
| A23 | Soumission d’un storyboard puis remise d’un MP4 | Storyboard présenté comme plan; MP4 vérifié présenté comme version avec provenance; décisions distinctes. |
| A24 | Conversation de deux projets et plus de 100 messages | Vue projet/pagination retrouvables, historique global explicite; aucun message durable supprimé par le filtre. |

**Mesure avant/après**, à relever sur le même scénario et le même build : temps jusqu’au premier aperçu exploitable; saisies répétées; changements de surface imposés; demandes sans prise en charge; résultats non retrouvés; erreurs de contexte; reprise après interruption; corrections rattachées à la bonne version. Valeurs initiales non mesurées. Aucun score de qualité, taux de panne, gain chiffré ou délai de réalisation n’est inventé.

## 8. Preuves déterminantes de la révision 3

Chemins relatifs au dépôt; lignes relevées le 24 octobre 2026 avant insertion de cette révision documentaire. Les références portent sur les sources présentes, pas sur une certification du binaire installé.

| Réf. | Sources relues et portée |
|---|---|
| R01 | `app/domain/tool-catalog.ts:26–38`; `app/components/unified-studio-shell.tsx:145–150,525–540`; `app/components/studio-tools-dashboard.tsx:27–32,41–49,77–105`; `tests/tool-context-requirement.test.ts:5–17` : ouverture commune, limites des tests et explications résiduelles. |
| R02 | `native/track-content-desktop/src/app/production_ui.rs:439–513`; `src/planner.rs:40–75`; `src/app/run_state.rs:187` : titre, saisies et validation. Les `src/` abrégés ci-dessous partent de `native/track-content-desktop/`. |
| R03 | `src/media.rs:28`; `src/app/project_media_ui.rs:592–625`; `src/agent_cli/media_catalog.rs:83–97,111–161` : références, galerie et sauvegarde révisionnée. |
| R04 | `src/app/production_ui.rs:537–585,699–792`; `src/app/run_state.rs:208`; `src/agent_cli/agent_runs.rs:168–269,351`; `src/agent_contract.rs:61–83` : contrôles, contrats de plan et revue. |
| R05 | `app/domain/tool-catalog.ts:1–21`; `src/tool_catalog.rs:48–826,1021–1229`; `src/tools_web_workspace.rs:20–21,228–255`; `app/components/studio-tool-workspace.tsx:265–271` : inventaires, scripts raccordés et web intégré. |
| R06 | `src/agent_runtime/contract.rs:10–20`; `src/agent_runtime/store.rs:150–181,232–241,282–283`; `src/app/agent_runtime_state.rs:125,164–170,414–430`; `src/app/agent_runtime_ui.rs:14–79`; `native/track-content-desktop/agent-control/core.mjs:120–153` : cible, reçus et conversation. |
| R07 | `src/agent_cli/editing_studio.rs:110–129`; `src/editing_studio/media.rs:315`; `src/sites.rs:1975`; `tools/studio-review-publish.mjs:22–69,73–108` : artefacts, empreintes et présentation existante. |
| R08 | `src/editing_studio/workspace/composition_render.rs:84–100,402–478`; `tools/studio-composition-render.mjs:438–495,529–539`; `app/components/dynamic-text-workspace.tsx:13,144–149`; `app/components/quiz-video-workspace.tsx:29,120–125` : rendu officiel et chemins historiques encore courants. |
| R09 | `tools/agent-script-manager.mjs:19–44,150–160`; `app/api/desktop/session/route.ts:18–92` : résolution de périmètre et dépendances exactes de l’endpoint. |
| R10 | `app/features/production/browser-drafts.ts:1,35–38,89–105`; `app/features/production/workspace-store.ts:199–210,455–460`; `app/features/ideas/idea-draft-store.ts:118–128`; `app/features/production/local-cache-reset.ts:10–29,72–100`; `app/components/local-reset-panel.tsx:15–29`; `app/components/tools-browser-storage-export.tsx:12–27` : sauvegardes locales, reset et export séparé. |
| R11 | `tools/agent-script-runner.mjs:10,85–90,153,190–196`; `tools/local-process.mjs:93–127`; `tools/resource-scheduler.mjs:177–190,272–287,331–335` : logs, enfants et baux. |
| R12 | `app/components/tools-review-center.tsx:103–128,170–202`; `src/app/editing_studio_editor_ui.rs:62`; `src/editing_studio/store.rs:270–331` : objets et erreurs de revue distincts. |
| R13 | `src/app/project_state.rs:70–71,115–150,624–679`; `app/features/studio/use-tools-desktop-project-context.ts:104–184` : générations, activation et projection vérifiée par surface. |
| R14 | `src/app.rs:640–654,3662–3666`; `src/app/shell_ui.rs:29–65,203–241`; `src/work_panel.rs:6–17,69–81`; `src/shell_icons.rs:497–571,574–644`; `native/track-content-desktop/Cargo.toml:27` : destinations, dock et sémantique des contrôles. |

Contrôle documentaire final : références de fichiers résolues, couverture des 19 IDs web, 13 constats N01–N13 et huit nouveaux scénarios vérifiées; `git diff --check` réussi. Une relecture critique supplémentaire des risques N08–N13 et du reset a confirmé leur portée statique et leurs réserves. Aucun test fonctionnel supplémentaire n’a été exécuté.

**Résultat de cette passe :** un tri plus précis et un ordre d’exécution, avec risques et preuves distingués. Aucune fonction supplémentaire n’est supprimée sur la seule base de cette analyse. Le premier chantier conseillé est la protection du travail local, puis une chaîne créative complète sur les capacités déjà présentes; les suppressions ciblées deviennent possibles à mesure que leurs remplacements sont qualifiés.

---

## Base historique — révision 2 et tranche d’implémentation antérieure

Les constats et statuts ci-dessous décrivent leur révision d’origine. Pour F03/F04, les priorités et les nouvelles limites, appliquer la révision 3 ci-dessus.

### Révision 2 — seconde analyse approfondie

Révision 2 — 24 octobre 2026. Demande : concentrer Track Content sur la création vidéo de qualité avec coopération utilisateur–agent. Cette seconde analyse confronte le premier tri aux propriétaires réels du code, aux contrats d'exécution et aux ruptures du parcours. Elle modifie les priorités du premier plan; ce n'est pas une seconde tranche d'implémentation. Les changements web de la première tranche restent présents et non livrés par cet audit. Ce document possède les arbitrages produit; [la référence UI](interface-ui-ux-reference.md) conserve l'inventaire des écrans et leurs preuves.

**Conclusion : le problème principal est la continuité du travail entre capacités, contexte, tâches et résultats. Le retrait de boutons vient après la correction de ces contrats.** La source comporte déjà un chemin PixiJS/WebGL 2/WebCodecs; le statut natif « partiel » est trop grossier pour arbitrer chaque action; plusieurs outils courants utilisent encore HyperFrames; l'accès au catalogue média comporte une contradiction CapCut précise.

## Méthode et portée des preuves

- **Fait source** : branche, contrat ou requête effectivement lus dans cette révision. Un défaut déduit de branches incompatibles est signalé comme statique, sans prétendre l'avoir reproduit en fenêtre.
- **Risque** : scénario plausible dont l'effet réel reste à qualifier. Une absence de garde dans une fonction ne prouve pas son absence dans tout le logiciel.
- **Décision proposée** : arbitrage recommandé; ne décrit pas une fonction déjà livrée.
- **Preuve historique** : résultat daté, valable pour son build/périmètre. Les notes du 19 octobre ne remplacent pas la lecture des sources actuelles.

Périmètre : routeur natif, rail et dock, accueil/production, catalogue, Studio de montage et son rendu, accès web, maintenance, contrôle live, conversation, tâches agents, reprise et scheduler. Pas d'inventaire exhaustif de tous les contrôles, pas de mesure d'usage, de temps perdu ou de taux d'échec. Le contrôle live de cette seconde analyse retourne encore `running: false`, sans session. Aucun build, rendu, test fonctionnel, accès aux projets de production ou mutation métier n'est effectué. Les sources sont inspectées dans le dossier partagé existant; les modifications antérieures sont préservées.

## Résultat recherché

Un projet reste identifiable de l'idée au résultat. L'utilisateur doit comprendre la prochaine action, les décisions qui l'attendent et l'endroit où retrouver les sorties. L'agent doit pouvoir découvrir les capacités, vérifier les entrées, exécuter une tâche, suivre son état, reprendre après interruption et livrer dans ce même contexte.

Parcours cible proposé : **Projet et intention → Sources → Préparation → Montage → Revue et résultats**, avec retour de correction vers l'étape concernée. Ce sont des étapes de travail à organiser avec les surfaces existantes, pas cinq nouveaux écrans à ajouter. La création originale sans rush utilisateur doit rester possible; l'absence de CapCut ne doit bloquer que les actions qui en dépendent réellement.

Critères de tri : contribution au parcours, remplacement réellement qualifié, données et contrats possédés, coût de compréhension, possibilité de reprise. L'absence de preuve d'usage ne suffit pas à classer une fonction comme inutile.

## Arbitrage des destinations natives

Les 13 variantes de `Screen` sont déclarées dans `src/app.rs`; les entrées du rail sont définies dans `src/app/shell_ui.rs::NAVIGATION_RAIL_ORDER`. Les décisions ci-dessous sont des cibles, sauf mention de changement appliqué. Aucun écran Rust n'est supprimé par cette tranche.

| Destination existante | Décision | Raison et condition d'exécution |
|---|---|---|
| Accueil agents | Garder et recentrer | Montrer projet actif, travail en cours, blocage et prochaine décision; éviter un second catalogue exhaustif. |
| Projets | Garder | Point de reprise du contexte canonique; ne pas fabriquer un catalogue concurrent. |
| Importer les projets | Retirer du rail, intégrer à Projets comme action avancée | C'est une opération de migration, pas une étape quotidienne de création. Préserver aperçu, empreinte et confirmation. Maquette puis contrôle des accès existants requis. |
| Nouvelle production | Garder comme préparation de plan | La source annonce qu'aucune étape de production ne démarre depuis cette préparation. Relier les tâches au traitement/éditeur adéquat avant de le présenter comme chaîne de réalisation complète. |
| Opérations et résultats | Garder | Point de suivi et de reprise; relier chaque résultat à sa tâche et à ses entrées. |
| Modules | Garder comme accès spécialisé | Les outils restent disponibles, mais le parcours principal doit suggérer l'outil utile à l'étape courante. |
| Références | Regrouper avec les ressources de préparation | Références et presets sont des aides, pas des destinations concurrentes du projet. Préserver sources et exports existants. |
| Paramètres | Garder | Configuration, dépendances et diagnostics avancés. |
| Sites et médias | Garder | Recherche et tâches média; préserver les favoris Chromium et le registre des médias du projet comme responsabilités distinctes. |
| Navigateur | Garder | Surface de consultation et de pilotage agent intégrée; différente du catalogue de médias. |
| Studio de montage | Garder | Surface du travail créatif existant; relier sources, aperçu et résultats au contexte partagé. |
| HyperFrames Studio | Préserver le contrat explicite par projet; rôle à clarifier | L'utilisateur a demandé cet espace par projet et un démarrage explicite pouvant créer l'espace vide. Ne pas réduire ce contrat aux seuls projets historiques. Distinguer espace de travail et autorisation de créer une nouvelle composition HyperFrames. |
| Outils web | Garder comme application web autonome | La route `/tools` s’utilise dans le navigateur après lancement manuel de `pnpm dev`; elle n’est plus intégrée au Desktop. |

## Tri des outils natifs et web

`app/domain/tool-catalog.ts` expose 19 identifiants web. `src/tool_catalog.rs::execution_status` classe les modules natifs concernés comme partiels ou en attente; Scripts a aussi un statut partiel. **Ce statut ne démontre ni parité complète ni impossibilité de retirer certaines actions web.** La seconde analyse remplace l'arbitrage binaire « tout garder/tout supprimer » par une qualification action par action. Aucun retrait complet de module web n'est établi par les preuves collectées ici.

| Outils | Décision | Justification |
|---|---|---|
| captures, speech, media | Garder; regrouper dans Sources | Capture, transcription et classification ont des sorties différentes. Connecter leurs références plutôt que supprimer l'un des traitements. |
| voice, audio | Garder; regrouper dans Préparation audio | Narration/nettoyage et travail Audacity ne sont pas interchangeables; validations réelles encore déclarées manquantes. |
| capcut, reuse | Garder dans Montage | Audit/transitions et conversion de légendes ont des effets différents; préserver sauvegardes et contrôles du brouillon. |
| comparison, compilation | Garder comme recettes de montage | Comparaison A/B et assemblage de plans répondent à des besoins distincts. Ne pas imposer deux éditeurs généraux supplémentaires. |
| motion, dynamic-text, quiz-video | Garder l'intention métier; revoir les chemins de création exposés | Texte dynamique et quiz utilisent encore explicitement HyperFrames. Les placer visuellement parmi les outils courants ne les rend pas conformes au moteur cible; qualification ou migration par capacité nécessaire. |
| frame-animation, visual-variation, vectorize | Garder en accès spécialisé | Captures animées, variantes et SVG ne doivent pas occuper le premier niveau du parcours courant. Qualification à poursuivre avant tout remplacement web. |
| scripts | Garder | Entrée d'exécution déclarée, progression, annulation et résultats nécessaires à l'agent. |
| dossiers | Garder | Plan, prompts et retours utilisateur relient le travail éditorial et le travail agent. |
| hyperframes, motion-hyperframes | Sortir des choix ordinaires de création | Reprises historiques seulement selon la politique moteur. Conserver routes, données et commandes existantes. |

Le statut « historique » indique une place dans la navigation; il n'ajoute pas de blocage d'exécution aux anciens éditeurs. Les autres outils pouvant encore appeler un moteur historique ne sont pas certifiés compatibles PixiJS par ce tri.

## Première tranche de code — état acquis et limites

- Navigation web : séparer les deux outils HyperFrames historiques des outils courants, en conservant les URL et le choix d'un outil historique actif.
- Vue d'ensemble web : retirer ces deux cartes des missions courantes et les placer dans un groupe Historique replié.
- Vue d'ensemble web : regrouper santé, export du stockage et réinitialisation sous Maintenance; garder les opérations, revues et résultats dans le parcours courant.
- Ne pas changer les prérequis projet ou CapCut dans une modification de présentation. L'audit a repéré une discordance entre les exceptions du shell, les cartes verrouillées et le texte « Aucun outil ne fonctionne… » : sa correction exige une politique de capacités commune et une vérification des écritures de chaque outil.

Les sources concernées sont `app/components/studio-shell-configuration.tsx`, `studio-shell-navigation.tsx`, `studio-tools-dashboard.tsx`. Le compte rendu daté lié depuis `memory/index.md` porte les validations effectives.

Cette tranche réduit l'exposition visuelle de deux entrées et de la maintenance. Elle ne migre aucun moteur, n'interdit pas techniquement la création dans les anciens éditeurs et n'arrête pas les requêtes des composants montés dans `<details>`. Le texte du dashboard recommandant tous les outils courants pour une nouvelle vidéo est donc trop général au regard des moteurs réels. Il faudra le corriger avec la matrice des capacités, sans prétendre que ce rangement a réglé la production.

## Connexions et coopération à renforcer

| Contrat cible | Existant à réutiliser | Qualification nécessaire |
|---|---|---|
| Un contexte projet pour toutes les surfaces | `app/project_state.rs`, `app/project_selector_ui.rs`, pont `use-tools-desktop-project-context.ts` | Changer A→B pendant un chargement et une tâche; aucune sortie A ne doit être attachée à B. Vérifier aussi titre, propriétaire et liaison. |
| Source → traitement → résultat → montage | Catalogue média, opérations, artefacts et reçus existants | Vérifier références, empreintes, révisions et possibilité de retrouver la source d'une sortie. Ne pas fusionner les stockages par commodité. |
| Plan proposé puis exécution observable | Registre de scripts, scheduler et contrôle live | Montrer entrées, résultat attendu, état et blocage; conserver la décision utilisateur quand elle est requise. |
| Retour utilisateur attaché au résultat | Dossiers/prompts, revues et historique | Une correction doit viser une version et un artefact précis, puis créer une nouvelle sortie identifiable. |
| Reprise après panne | États durables des tâches et journaux | Fermer/relancer avec travail interrompu; distinguer succès vérifié, échec et sortie incomplète. |
| Accès agent prévisible | `agent-control.mjs`, catalogue et API/CLI métier | Découvrir capacités et session avant exécution; erreurs structurées avec prochaine action possible; ne pas exiger la reproduction de clics automatisables. |

Ces lignes sont des critères d'acceptation, pas des garanties déjà vérifiées. Ne pas ajouter un nouveau bus de synchronisation ou un nouvel historique avant d'avoir confronté les contrats existants à ces scénarios.

## Constats approfondis et conséquences

Les priorités ci-dessous sont des ordres de traitement, pas des probabilités ou mesures de gravité en production. **P1** désigne une rupture du parcours, une ambiguïté de cible/résultat ou une dette de confiance à traiter avant d'amplifier l'usage; **P2** une simplification ou une qualification suivante. Les références S01–S22 sont détaillées à la fin.

| ID | Nature et preuve | Conséquence pour la création | Décision et priorité |
|---|---|---|---|
| F01 | **Fait source : moteur officiel présent.** Renderer PixiJS avec contexte WebGL 2, rendu à temps explicite et encodage WebCodecs; runner lancé par le workspace natif [S01]. | Recréer un runner parallèle ferait perdre du temps et créerait une nouvelle divergence. L'existence du code ne qualifie pas le build courant. | Qualifier et consolider ce chemin; relever ses capacités réelles avant migration des outils. **P1**. |
| F02 | **Fait source : classement historique incomplet.** Texte dynamique et Quiz construisent/rendent des compositions HyperFrames tout en restant dans les missions courantes [S02]. | L'utilisateur peut suivre les choix recommandés et aboutir à un chemin que la politique moteur réserve aux reprises. | Distinguer intention métier, moteur et statut d'exécution. Corriger la promesse du dashboard. **P1**. |
| F03 | **Défaut statique : règles média contradictoires.** `toolsProject` omet l'exception `media`, alors que `renderTools` affiche sa liaison CapCut facultative [S03]. | Pour un projet sans liaison CapCut valide, le filtrage amont empêche de bénéficier de l'exception aval. Une fonction utile est bloquée par un prérequis étranger à sa mission. | Politique de capacités partagée; distinguer consultation/classification de l'import depuis CapCut. **P1**. |
| F04 | **Fait source : projet et draft confondus.** Le dashboard déduit « CapCut lié » de `activeProjectId && activeProject` [S04]. | Carte apparemment prête puis refus en ouvrant l'outil; configuration répétée et état peu fiable. | Séparer identité sélectionnée, données chargées, draft vérifié, service disponible et opération autorisée. **P1**. |
| F05 | **Fait source : préparation et exécution distinctes.** Production prépare un plan; le worker produit notamment `awaiting_agent` et `awaiting_review` [S05]. | Le parcours visuel peut paraître complet alors que le relais vers le travail créatif exige encore une prise en charge externe. | Associer chaque tâche prête à ses entrées, commande/éditeur, sortie attendue et réception du résultat. Préserver le plan existant. **P1**. |
| F06 | **Fait source : canal disponible ≠ agent en écoute.** Conversation et Envoyer se basent sur la session GUI; le message est publié durablement [S06]. | Une demande peut rester sans consommateur sans que l'utilisateur comprenne ce qui manque. Aucun arrêt effectif d'agent n'a été reproduit ici. | États distincts : publié, pris en charge, en travail, bloqué, à relire, terminé avec preuve. **P1**. |
| F07 | **Fait source : conversation globale.** Les 100 derniers messages sont lus sans filtre projet/session; le projet apparaît comme petit libellé [S07]. | Des demandes d'autres projets peuvent être associées mentalement au projet courant. Ce fait ne démontre pas une écriture dans le mauvais projet. | Vue du projet par défaut et historique global explicite; ne pas effacer l'historique. **P1**. |
| F08 | **Risque : garde de cible optionnelle.** `expected_project_id` est contrôlé s'il est fourni, mais le wrapper live ne l'injecte pas par défaut [S08]. | Une commande préparée sur A peut être traitée après changement vers B sans cette protection. La gravité dépend de l'action et de ses propres gardes. | Rendre la cible attendue systématique pour les commandes contextuelles; conserver les commandes globales explicites. **P1**. |
| F09 | **Limite statique : reprise par PID.** Le runner hydrate un run actif selon la présence du PID, sans établir son identité ni l'état de tous ses effets [S09]. | Processus réutilisé ou enfant survivant : état trompeur, relance potentiellement doublée. Scénario non exécuté ici. | Réconcilier instance, heartbeat, enfants, artefacts et effets externes avant reprise. **P1**. |
| F10 | **Risque : reçu live incomplet après fermeture.** Le résultat expose `session_live`, mais le statut enregistré peut rester `running`; aucune réconciliation trouvée dans cette frontière [S10]. | L'agent peut confondre absence de reçu et absence d'effet. | État explicite « session terminée, effet à vérifier »; pas de rejeu automatique d'une écriture incertaine. **P1**. |
| F11 | **Défaut statique : compte rendu de reset inexact.** `onsuccess`, `onerror` et `onblocked` résolvent la même promesse, puis le nom est ajouté à `indexedDbDeleted` [S11]. | Le logiciel peut annoncer une suppression réussie alors que la base n'a pas été supprimée. Le handler de l'UI ne présente pas d'erreur spécifique. | Enregistrer succès/échec/bloqué séparément. Décrire la portée réelle avant action : les clés couvrent aussi brouillons et templates. **P1**. |
| F12 | **Fait source : accessibilité native incomplètement équipée.** Le manifeste désactive les features par défaut d'eframe sans activer `accesskit`; certains boutons dessinés n'ajoutent pas le label `widget_info` présent sur d'autres [S12]. | La lisibilité pour un humain et l'accès sémantique aux commandes peuvent diverger. Aucun lecteur d'écran n'a été essayé. | Vérifier les features résolues, nom/rôle/état des contrôles, focus et navigation clavier; accès CLI métier en parallèle. **P1** pour le parcours principal. |
| F13 | **Fait source : Sources encore orienté chemins.** Les entrées fichier/dossier de Production demandent un chemin complet malgré les catalogues média existants [S13]. | Copie de chemins, ambiguïtés de source et perte du lien entre fichier et projet. | Sélection d'une source enregistrée ou import explicite; chemin libre en accès avancé. **P2**. |
| F14 | **Fait source : maintenance repliée mais active.** Le panneau santé reste monté, polling à 30 secondes [S14]. | Le premier nettoyage n'établit aucun gain CPU/mémoire; cacher n'est pas suspendre. | Mesurer avant de différer les composants. Ne pas supprimer la surveillance utile aux tâches actives. **P2**. |
| F15 | **Risque de diagnostic incomplet.** `listRuns` ignore les JSON de run illisibles [S15]. | Une liste raccourcie peut sembler exhaustive alors qu'un historique est corrompu. | Avertissement d'historique partiel et diagnostic des fichiers concernés; préserver le fichier pour réparation. **P2**. |
| F16 | **Portée à qualifier.** L'accueil filtre les plans par projet, mais compte localement les scripts depuis toute la collection `scripts.history` [S16]. | Les indicateurs peuvent mélanger activité globale et activité du projet selon la provenance de cette collection. Pas de mauvais filtrage amont démontré. | Déterminer cette provenance puis nommer clairement les deux portées. **P2**. |

### Protections acquises à conserver

Le tri ne doit pas retirer les mécanismes qui rendent l'automatisation vérifiable :

- Le pont Desktop→web vérifie révision, propriétaire, présence, archive, titre et draft; le catalogue natif rejette les générations périmées, et le changement de projet prépare le Studio avant engagement [S17]. La suite est une qualification de ces protections, pas la création d'un autre état global.
- Le protocole de tâches agent possède déjà prise en charge et validation/soumission de résultat [S18]. Le panneau Conversation n'est pas ce protocole d'exécution; les relier explicitement évite d'en inventer un troisième.
- La première persistance du statut `running` du runner est maintenant dans le `try`; le nettoyage et la seconde tentative de sauvegarde terminale existent [S19]. Le défaut historique « persistance avant try » ne doit plus être présenté comme défaut actuel.
- Le scheduler réserve RAM/CPU/verrous à l'admission et suit les PID déclarés [S20]. C'est une coordination à préserver; ce ne sont pas des limites matérielles garanties ni une mesure de pic mémoire.
- Le partage CLI/Desktop vérifie le service et le propriétaire; sinon l'historique reste isolé au terminal [S21]. Un `projectId` égal ne suffit pas à annoncer une opération visible dans Desktop.
- Le Studio possède des versions, commentaires et corrections [S22]. Le feedback créatif doit réutiliser ces structures, avec cible précise, plutôt que devenir une consigne flottante dans la conversation globale.

## Responsabilités et connexions à rendre explicites

| Élément | Propriétaire / portée actuelle à préserver | Connexion utile | Confusion à retirer |
|---|---|---|---|
| Identité de production | Registre canonique `project/`; projections D1 et Desktop | Même `projectId` vérifié pour les surfaces et reçus | Créer un projet web/natif supplémentaire pour contourner un manque de synchronisation |
| État métier web | Stores/Redux et persistance web existante | Mutations et invalidations du domaine propriétaire | Supposer qu'un formulaire natif rend ces données inutiles |
| État métier natif | SQLite, plans, tâches, artefacts et révisions | Projections explicites et références vers les sorties | Fusionner les bases pour réduire le nombre de stockages visibles |
| Source média | Fichier + référence catalogue + empreinte | Source → traitement → dérivé; copie/import vérifié quand nécessaire | Confondre favori web, URL observée et média local prêt au montage |
| Plan | Recette et tâches versionnées | Tâche prête → prise en charge → résultat contractuel | Confondre plan produit et vidéo réalisée |
| Opération | Run et journal du moteur propriétaire | `projectId`, entrée/révision, état, annulation, reçu | Afficher uniquement un succès de processus sans sortie contrôlée |
| Version créative | Studio : rendu/planche/version et commentaires | Retour daté/timecodé → correction → nouvelle version | Compter un export techniquement valide comme validation artistique |
| Conversation | Événements durables actuellement globaux | Message → projet → tâche/artefact quand il y en a un | Assimiler message publié et agent actif |
| Navigateur | Profil et session CEF ou WebView2 selon surface | Acquisition/consultation → import média explicite | Promettre une session commune entre profils distincts |

Décision : **relier les autorités existantes, réduire les doubles saisies, et n'afficher qu'un état principal pour une même action.** Une connexion doit préciser qui écrit, qui lit, comment le changement est invalidé et quelle révision est concernée. Un lien de navigation ne vaut ni synchronisation des données ni transfert de propriété.

Le schéma suivant décrit ces relations cibles; il ne certifie pas leur intégration actuelle :

```mermaid
flowchart LR
    P[Projet et intention] --> S[Sources référencées]
    P --> T[Plan et tâches]
    S --> T
    T --> C[Prise en charge agent]
    C --> E[Capacité et moteur vérifiés]
    E --> R[Sortie et reçu]
    R --> V[Version dans le Studio]
    V --> U[Revue utilisateur]
    U -->|Correction ciblée| T
    U -->|Version acceptée| F[Export contrôlé]
```

### Contrat minimal de coopération proposé

L'utilisateur fixe intention, contraintes et appréciation du résultat. L'agent traduit cette intention en tâches vérifiables, exécute les opérations automatisables et présente les preuves. Les validations existantes restent attachées à l'effet et aux paramètres exacts; la demande de simplification n'autorise pas à supprimer toutes les confirmations.

Pour chaque tâche, le parcours doit rendre accessibles : objectif; projet et sources; capacité/moteur choisi; agent ayant pris en charge; sortie attendue; progression ou blocage; action suivante; résultat/version à relire. Il ne faut pas exiger que l'utilisateur maîtrise les noms de scripts ou de runtimes pour demander une vidéo.

Pour une correction « le texte arrive trop tôt », la cible attendue est une version et une plage de temps, puis une nouvelle version identifiable. Le projet, les sources et les commentaires précédents restent retrouvables. L'agent doit pouvoir marquer une tâche bloquée avec une cause et une prochaine action, sans annoncer un succès créatif sur le seul code de sortie d'un outil.

## Arbitrage des doublons par capacité

Une interface et une capacité sont des unités différentes. Un module peut contenir un éditeur, un moteur, un historique, des données et une action d'export; leurs remplacements n'ont pas forcément la même maturité. Le retrait d'une carte de navigation est réversible; supprimer un domaine ou des données demande d'autres preuves.

| Capacité | Surface à privilégier proposée | À conserver tant que non transféré | Preuve avant retrait d'un accès concurrent |
|---|---|---|---|
| Choix du projet dans Desktop | Sélecteur global natif | Vérification du pont et états de refus web | A→B→A sur toutes les surfaces; titre/draft/propriétaire identiques |
| Import de données historiques | Projets → action avancée | Aperçu, empreinte, reçus et reprise d'import | Même opération accessible, diagnostic et données préservés |
| Brief et plan | Production native, reliée aux dossiers éditoriaux | Contenu éditorial et résultats antérieurs du propriétaire actuel | Plan et notes retrouvables; tâche exécutable depuis la bonne étape |
| Acquisition de sources | Sites/navigateur et catalogue média projet | Sessions et favoris Chromium, commandes API/CLI existantes | URL → fichier vérifié → entrée catalogue → usage dans un montage |
| Montage et revue d'une version | Studio de montage natif | Versions, commentaires, exports et anciens rendus | Import, rendu, lecture, commentaire et correction dans un même projet |
| Exécution d'un script | Registre/runner commun; UI courante choisie selon action | Journaux, annulation et historique durable | Même contexte, mêmes paramètres, reprise/effets et reçus comparables |
| Consultation d'un résultat | Depuis le projet et sa tâche; lecteur partagé | Téléchargement/copie/export des formats existants | Résultat ancien et nouveau retrouvés sans sélection manuelle d'un autre projet |
| Action CapCut spécialisée | Natif si cette action précise est qualifiée | Action web absente du natif ou données métier non reprises | Précontrôle, copie/brouillon exact, effet, sauvegarde et résultat contrôlés |
| Graphisme animé | Chemin PixiJS existant une fois qualifié pour la capacité | Reprises historiques et capacités non migrées | Parité sur scène représentative : timing, texte, audio, transparence et export |

Le bon résultat n'est pas « zéro outil web ». C'est **une entrée recommandée par action**, avec les autres accès nécessaires en contexte ou en mode avancé. Aucune nouvelle page de choix natif/web ne doit être imposée avant chaque traitement.

### Protocole de retrait

1. Nommer l'action exacte et ses consommateurs, y compris CLI, liens profonds, presets et données anciennes.
2. Qualifier son remplaçant sur une entrée représentative et une ancienne sortie; comparer contrats, erreurs et reprise.
3. Déplacer l'accès ordinaire vers ce remplaçant; conserver un accès historique contextualisé si nécessaire.
4. Observer les liens et données qui restent dépendants de l'ancien chemin. Un inventaire des appels ne mesure pas l'usage réel.
5. Supprimer le code d'interface devenu sans responsabilité seulement après transfert des contrats. Toute suppression de données exige une décision distincte et un traitement explicite des sauvegardes.

La destination live `import` reste déclarée par le schéma et le catalogue de capacités. Les anciennes formes génériques `module:<module_id>` et `reference:<reference_id>` ne sont plus routées : seuls les alias explicites du schéma, notamment `module:motion`, sont acceptés. Retirer une destination du rail n'autorise donc pas à casser `import`; toute évolution de ces adresses doit conserver le schéma, le catalogue, le routeur et leurs tests cohérents.

## Architecture d'interface proposée

Le rail principal doit refléter le travail quotidien : reprise du projet, préparation du travail, accès aux sources et consultation des résultats. Le Studio demeure la surface créative. Modules spécialisés, imports, références, diagnostics et terminal doivent être accessibles là où ils servent. Les noms définitifs et positions attendent la comparaison code/capture et les maquettes natives.

Le premier plan sous-estimait le dock partagé. `work_panel.rs` déclare aussi Accueil, Agents, Terminal, Journal, Ports, Sortie, Navigateur, Aperçu vidéo et Média. Ce ne sont pas neuf variantes supplémentaires de `Screen`, mais leur exposition participe à la complexité. Décision proposée :

- Conversation/prise en charge et aperçu du résultat restent proches du travail courant.
- Journal, Sortie et Ports sont regroupés comme diagnostic de la tâche, tout en gardant leurs contenus distincts.
- Terminal reste un outil avancé; ne pas le supprimer, car il sert au diagnostic et au travail local. L'accès métier agent doit privilégier les commandes structurées existantes.
- Navigateur plein écran et navigateur du dock peuvent représenter le même travail dans deux dispositions. Qualifier restauration, cible et focus avant d'en supprimer une.
- Aperçu vidéo et Média ont des usages potentiellement distincts; ne pas fusionner uniquement leurs libellés. Vérifier formats, sélection, état de lecture et rattachement avant arbitrage.

**Accessibilité humaine** : libellé compréhensible, focus visible, ordre clavier, absence de piège entre egui et WebView, raccourcis sans conflit, zoom/DPI et tailles minimales. **Accessibilité agent** : capacités découvrables, entrées structurées, cible explicite, état observable, annulation et erreur exploitable. Les deux doivent être qualifiées; CDP ne remplace pas une API métier, et une CLI ne prouve pas qu'une interface est accessible au clavier.

### Ce qu'il serait contre-productif de réécrire

Une refonte tout native imposerait le transfert de nombreux états métier et parcours encore partiels. Une refonte tout web abandonnerait des capacités natives déjà raccordées, le contrôle local et le travail engagé sur le Studio. Aucune de ces réécritures globales n'est justifiée par cet audit. La direction recommandée reste hybride, avec un accès principal choisi par capacité et une présentation commune du projet.

La stabilité doit aussi traiter les frontières d'écriture et d'exécution. `sites.rs`, `storage.rs`, `app/script_ui.rs`, `dossiers.rs` et la façade `app.rs` concentrent encore de grandes responsabilités. Leur taille n'est pas une preuve de panne ni une raison de les découper arbitrairement. Appliquer le plan existant `rust-quality-reform.md` quand une correction touche une frontière : isoler domaine, persistance et adaptateur; ne pas ajouter la logique du nouveau parcours dans la façade. Préserver les contrôles de source, révision, sauvegarde, annulation et publication des sorties.

## Lots d'exécution révisés

| Lot | Périmètre et propriétaire | Fin vérifiable | Retour / protection |
|---|---|---|---|
| L1 — vérité des capacités | Domaine des outils + shell/dashboard web; F02–F04 | Une politique commune distingue projet, CapCut, moteur et service; cas `media` sans CapCut traité; états cartes/outil concordants | Garder les routes et identifiants. Ne pas retirer les gardes d'écriture CapCut. |
| L2 — confiance et cible | Contrôle live, conversation et retour de maintenance; F06–F08/F11 | Accusé de prise en charge distinct; portée projet claire; garde attendue sur action contextuelle; reset rapporte ses vrais états | Réutiliser événements/IDs et contrats existants. Aucun effacement d'historique. |
| L3 — consolidation du moteur actuel | Studio, renderer et runner; F01–F02 | Précontrôle, aperçu, frame arbitraire, export audio/vidéo, annulation et reçu qualifiés sur la révision retenue | Garder chemins historiques tant que parité des capacités non acquise. |
| L4 — continuité créative | Production, tâches agents, catalogue média, Studio; F05/F13 | Brief → source référencée → tâche prise → sortie présentée → commentaire → correction → export | Préserver révisions et résultats antérieurs; aucun catalogue concurrent. |
| L5 — panne et réconciliation | Runner, contrôle live et scheduler; F09–F10/F15 | Arrêt brutal, enfant survivant, reçu absent et historique corrompu donnent un état honnête; relance sans duplication | Vérifier l'effet avant rejeu; préserver journaux et fichiers corrompus. |
| L6 — simplification native et accessibilité | Propriétaires UI/shell; F12/F16 | Captures correspondantes, maquettes, Import regroupé dans Projets, dock plus clair, parcours clavier et revue visuelle | Pas de suppression de fonction derrière un déplacement. Respecter le skill natif. |
| L7 — retraits ciblés | Un propriétaire par action web remplacée | Matrice de parité et reprise d'ancien résultat validées pour l'action; accès principal unique | Retrait progressif des points d'entrée, puis code sans consommateur; aucune suppression automatique des données. |

L1 et L2 passent avant une nouvelle vague de rangement du rail. L3 réutilise l'implémentation existante. L4 permet de juger l'utilité réelle des capacités. L5 doit être qualifié avant de considérer les relances fiables; ses corrections urgentes peuvent avancer sans attendre L4. L6 exige des preuves visuelles; L7 dépend des preuves par action et n'attend pas une parité globale de tous les modules. Aucun délai ni coût de réalisation n'est chiffré sans estimation des lots.

## Matrice d'acceptation à exécuter

Les cas suivants sont un protocole proposé, **pas des tests exécutés dans cet audit**. Fixtures dans le dossier existant, budget et scheduler pour calculs lourds; aucun brouillon utilisateur modifié pour prouver un parcours.

| Cas | Situation | Résultat attendu / preuve |
|---|---|---|
| A01 | Projet canonique sans CapCut, ouvrir le catalogue média | Consultation/classification possibles si leurs données sont disponibles; seul l'import CapCut demande sa liaison. |
| A02 | Projet sans draft, outil qui écrit dans CapCut | Refus avant effet, motif spécifique et prochaine action; aucun faux « CapCut lié ». |
| A03 | A→B→A rapide avec réponses réseau/worker tardives | Projet affiché, données et nouvelles sorties concordent; réponse périmée rejetée. |
| A04 | Commande agent préparée sur A, reçue après passage à B | Action contextuelle refusée avec la garde attendue; aucun geste ni dépôt sur B. |
| A05 | Message envoyé sans agent consommateur | État publié/en attente, aucune promesse d'exécution; reprise possible après prise en charge. |
| A06 | Conversation A puis B et vue globale | Vue projet sans mélange implicite; historique global explicite et messages retrouvables. |
| A07 | Plan avec tâche agent puis résultat invalide/valide | Claim et schéma effectifs; résultat invalide refusé; résultat valide lié à sa tâche/révision. |
| A08 | Source utilisateur et création originale | Import ou sélection sans recopies inutiles; les actions sans CapCut restent possibles selon leurs contrats. |
| A09 | Montage graphique sur moteur actuel | Backend/version rapportés; frame demandée directement cohérente; dimensions/cadence/audio et décodage complet contrôlés. |
| A10 | Retour sur une version à un repère précis | Commentaire conservé; correction liée; nouvelle version présentée sans remplacer silencieusement l'ancienne. |
| A11 | Annulation et fermeture brutale pendant rendu/import | État et ressources réconciliés; enfant survivant identifié; pas de faux succès ni de doublon après reprise. |
| A12 | Effet effectué mais reçu live absent | Résultat déclaré incertain; vérification idempotente avant toute relance. |
| A13 | Reset IndexedDB réussi, bloqué puis en erreur sur fixture | Trois rapports distincts; aucune base bloquée/échouée comptée comme supprimée. |
| A14 | Service hors ligne, propriétaire refusé, historique illisible | Anciens résultats lisibles quand possible; portée partielle/blocage visible; aucune adoption d'une autre identité. |
| A15 | Clavier seul, lecteurs sémantiques, dock et petites fenêtres | Nom/rôle/état/focus vérifiables; pas de contrôle essentiel coupé; retour depuis la WebView possible. |
| A16 | Ancien lien web et résultat historique après retrait d'un accès | Résultat retrouvable; reprise ou redirection contextualisée; provenance et moteur conservés. |

Mesures à relever pendant ces scénarios : temps jusqu'au premier aperçu exploitable; actions manuelles répétées; demandes restées sans prise en charge; erreurs de contexte; reprises nécessitant un diagnostic manuel; retours créatifs correctement rattachés; résultats retrouvés sans recherche de chemin. Les valeurs de départ sont **non mesurées**. Le nombre d'écrans supprimés ne sera pas un indicateur de qualité suffisant.

## Registre des preuves de cette seconde analyse

Chemins relatifs au dépôt, lignes relevées le 24 octobre 2026. Les numéros sont des repères de cette révision et peuvent changer après modification.

| Réf. | Sources et repères déterminants |
|---|---|
| S01 | `native/track-content-desktop/src/editing_studio/composition-renderer.js:80–96,332,350–467` : WebGL 2, frames et encodage; `src/editing_studio/workspace/composition_render.rs:177` : runner; `tools/studio-composition-render.mjs:463,511,530–536` : version moteur, bail et reçu; `src/app/editing_studio_composition_ui.rs:144` : action UI. Les chemins `src/` abrégés de cette ligne et des suivantes partent de `native/track-content-desktop/`. |
| S02 | `app/components/dynamic-text-workspace.tsx:13,66,144–149`; `app/components/quiz-video-workspace.tsx:29,77,120–125` : HyperFrames; `studio-tools-dashboard.tsx:29,111` : exposition courante et recommandation. |
| S03 | `app/components/unified-studio-shell.tsx:144,524–550` : exceptions différentes entre sélection du projet et rendu de l'outil. |
| S04 | `app/components/studio-tools-dashboard.tsx:25,46,93–102` : présence du projet, libellé de liaison et carte utilisable. |
| S05 | `native/track-content-desktop/src/app/production_ui.rs:34,578–583`; `src/worker.rs:637–638`; `recipes/data-explainer.json:58–68` : limites de préparation/exécution. |
| S06 | `native/track-content-desktop/src/app/agent_runtime_ui.rs:14–21,67–79`; `src/app/agent_runtime_state.rs:414–430` : session, envoi et événement durable. |
| S07 | `native/track-content-desktop/src/agent_runtime/store.rs:282–283`; `src/app/agent_runtime_ui.rs:27–42` : requête globale et affichage. |
| S08 | `native/track-content-desktop/src/agent_runtime/contract.rs:17–18`; `src/app/agent_runtime_state.rs:164–170`; `native/track-content-desktop/agent-control/core.mjs:129–130` : garde optionnelle. |
| S09 | `tools/agent-script-runner.mjs:454–478` : hydratation selon PID. |
| S10 | `native/track-content-desktop/src/agent_runtime/store.rs:70–79,162,181,232–241` : fermeture, prise, finalisation et lecture du statut. |
| S11 | `app/features/production/local-cache-reset.ts:10–24,72–100`; `app/components/local-reset-panel.tsx:15–29,46–47` : portée, suppression, rapport et action. |
| S12 | `native/track-content-desktop/Cargo.toml:27`; `src/shell_icons.rs:497–571` comparé à `574–644` : labels des boutons; `eframe-0.33.3/Cargo.toml:57–64` dans le cache Cargo local : feature AccessKit. Pas de paquet AccessKit trouvé dans le lockfile inspecté. |
| S13 | `native/track-content-desktop/src/app/production_ui.rs:506–513`; `app/components/studio-tool-workspace.tsx:156–174` : entrées chemin et références média. |
| S14 | `app/components/studio-tools-dashboard.tsx:124–130`; `app/components/tools-health-panel.tsx:8–10` : composant monté et polling. Les lecteurs de résultats et revues partagent déjà une query RTK identique; ce relevé ne prouve pas des requêtes dupliquées. |
| S15 | `tools/agent-script-runner.mjs:516–526` : historique illisible ignoré. |
| S16 | `native/track-content-desktop/src/app/home_dashboard_ui.rs:47–68,211` : filtres locaux et compteurs. |
| S17 | `app/features/studio/use-tools-desktop-project-context.ts:104–115,166–184`; `native/track-content-desktop/src/app/project_state.rs:70–71,175–178,624–679` : contrôles et changement de projet. |
| S18 | `native/track-content-desktop/src/agent_cli/agent_runs.rs:219–269,300–388,422` : prise en charge, schéma, soumission et identité du plan. |
| S19 | `tools/agent-script-runner.mjs:366–411,428–449` : protection de la persistance et nettoyage. |
| S20 | `tools/resource-scheduler.mjs:186–190,312–328` : nettoyage des baux et admission. |
| S21 | `tools/agent-script-manager.mjs:19–36` : propriétaire/session vérifiés et repli terminal. |
| S22 | `native/track-content-desktop/src/editing_studio/store.rs:270–331,422–588`; `src/editing_studio/design.rs:1066–1153,1428` : commentaires, révisions et résolution. |

### Décisions finales de cette analyse

**Garder** les capacités de création, le Studio, les projets, médias, opérations, versions, commentaires, commandes structurées et protections de contexte. **Regrouper** les accès de migration/diagnostic et les outils spécialisés autour de leur étape de travail. **Corriger d'abord** la vérité des capacités, les états de prise en charge, la cible des commandes et les reçus trompeurs. **Retirer progressivement** les points d'entrée concurrents lorsque leur action a un remplaçant qualifié; supprimer ensuite uniquement le code qui n'a plus de responsabilité.

Restent non établis : usage réel de chaque outil, performance et stabilité du build courant, qualification graphique/artistique du moteur, accessibilité en fenêtre, validité de tous les liens historiques et parité des données par action. Ces inconnues n'interdisent pas de simplifier; elles déterminent les preuves à obtenir avant les retraits qui pourraient faire perdre une capacité ou une donnée.


## Tranche appliquée — règles d’accès communes (24 octobre 2026)

Cette tranche de code suit la révision 2 documentaire ci-dessus. Elle traite une partie de L1 (F03/F04), pas l’ensemble du programme de simplification.

- `app/domain/tool-catalog.ts::toolContextRequirement` définit l’exigence d’ouverture : aucun projet pour Dossiers; projet pour Média, Scripts, Vectorisation et les deux outils historiques HyperFrames; liaison CapCut pour les autres outils actuellement dépendants.
- Le shell et les cartes partagent cette politique. La vue d’ensemble reste accessible avec un projet sans CapCut. L’ouverture du catalogue média ne dépend plus d’une exception oubliée dans le filtrage amont.
- Les cartes distinguent projet actif et liaison CapCut valide. Le raccourci principal ouvre le catalogue média quand le projet n’a pas de liaison valide. Les gardes des actions CapCut restent en place, notamment l’import dans le classificateur.
- Les 19 identifiants, routes et accès historiques restent disponibles. Aucun module natif, donnée ou moteur n’a été supprimé dans cette tranche.

Validation automatisée : tests de politique et contrats cockpit, **11/11 réussis**. Le test d’inventaire extrait désormais uniquement `TOOL_IDS`, au lieu de traiter toute chaîne du fichier comme un identifiant. Ces contrôles ne prouvent pas la synchronisation en fenêtre ni l’accessibilité. A01/A02 restent à exécuter dans le logiciel; aucune revue visuelle du build n’est revendiquée.

Décision de suite : terminer L1/L2 avant les retraits L7. Les candidats de retrait restent Importer du rail, les accès concurrents qualifiés par action et les diagnostics exposés hors contexte; aucune parité native complète n’est établie pour autoriser la suppression globale d’un module Web Tool.

Contrôles complémentaires de cette tranche : `pnpm exec tsc --noEmit` réussi; `git diff --check` réussi. ESLint ciblé échoue sur `react-hooks/set-state-in-effect` dans `unified-studio-shell.tsx` (fermeture du gestionnaire quand Desktop contrôle le projet). La même instruction existe dans HEAD; elle précède cette tranche et n’a pas été modifiée.

## Tranche native appliquée — import avancé et contexte unique du brief (24 octobre 2026)

Cette tranche traite une partie de L6 et N01; elle n’achève pas le programme ni les arbitrages de parité web/native.

- Retrait d’**Importer les projets** du rail principal. Le menu **Fichier** et la route agent `import` restent disponibles. Dans Projets, le panneau replié **Données existantes** ouvre l’import sans démarrer une migration; aperçu et confirmation restent requis.
- Dans le brief, suppression du second bloc projet et du champ « Titre exact du projet ». Le titre actif et son `projectId` restent dans le contexte global.
- Le titre est dérivé de `registry_projects`. À la création, le worker relit `project/Info.md` et vérifie que le projet est encore actif, que les titres canoniques et natifs concordent, et qu’il n’est pas archivé avant `save_plan`. La validation de stockage demeure en place. Le champ de source et le reste du workflow ne changent pas.
- Aucun élément de production ni import n’a été modifié par l’application du changement.

Le build diagnostic `74c25e7cfe5ccb2ea1a9e4ec97b59260a40a1fd24df9f801bc8ec578769703ac` a réussi; SHA-256 de l’exécutable : `c040be0d3d9d158a72aab9225b14c67a4be43f2fe67bc54c183d5b13b8795b5f`. 43 avertissements Rust préexistants hors des fichiers modifiés. Aucun test automatisé n’a été lancé. Les trois captures live, leurs empreintes et les limites WebView sont consignées dans [la fiche de preuve](../../../design/native-desktop-mockups/product-simplification-2026-10-24/README.md). L’erreur du pont d’agents reste visible; aucune synchronisation n’est annoncée comme réussie.

Restent ouverts : sélection directe d’une source projet, prise en charge explicite tâche→agent, présentation d’une version vidéo à partir du rendu, revue clavier/accessibilité et examen action par action des remplacements Web Tool.
