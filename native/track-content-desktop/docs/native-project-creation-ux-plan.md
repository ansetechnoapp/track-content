# Plan CTO — création de projet compréhensible dans Desktop et synchronisée avec /tools

## Livraison complémentaire du 5 octobre 2026

Le formulaire natif « Créer un projet » demande le titre, montre l’aperçu du gestionnaire canonique puis propose sa confirmation. La CLI expose `projects preview-create` et `projects create --confirm`. Le web utilise le même gestionnaire via le service Node des dossiers, compatible avec le worker Cloudflare. Le gestionnaire conserve son journal et vérifie Desktop avant succès. L’affichage lit directement `project/` et partage un profil physique hors AppX. Voir [le compte rendu des vérifications et limites](../../../memory/2026-10-05/desktop-project-coordinator-resolution.md). Les lots et limites métier historiques ci-dessous doivent être lus avec cette mise à jour.

Date : **4 octobre 2026**  
Statut : **première tranche d’interface et d’audit livrée; coordinateur et synchronisation automatique non livrés**  
Périmètre : création et première ouverture d’un projet de production dans Track Content Desktop, raccordement au registre canonique `project/` et maintien de la parité avec `/tools`.

Ce document complète le [plan du registre projet commun](./project-registry-sync-plan.md). Il transforme le constat UX en séquence de réalisation avec des critères d’acceptation vérifiables.

## Avancement vérifié — 4 octobre 2026

- **Livré** : l’écran natif s’intitule « Projets », distingue sa bibliothèque SQLite locale du registre commun, et son bouton « Créer un projet » ouvre le même gestionnaire `/tools` dans la WebView Desktop. Le gestionnaire affiche le contrat d’audit partagé pendant son ouverture.
- **Livré** : l’assistant commence par le titre exact, puis demande un objectif sans en présélectionner un, et n’offre que les brouillons CapCut non liés dont le titre est exactement celui saisi.
- **Livré** : le contrat API d’audit v3 porte `auditId`, `action: audit`, `operationId: null`, `checkedAt`, un statut fermé, des comptes nullable et les détails de divergence/indisponibilité. `/tools` actualise l’audit toutes les 30 secondes quand le gestionnaire est visible; un contrôle contradictoire est rejeté.
- **Livré** : les écritures serveur Studio qui créent, archivent, renomment ou modifient une liaison CapCut sont refusées tant que le coordinateur n’est pas prêt. Les commandes natives d’identité autonomes sont retirées du catalogue et refusées par la CLI.
- **Corrigé avant activation** : une tentative de synchronisation Desktop ajoutée dans ce lot appelait `apply_d1_import` au démarrage puis toutes les 30 secondes, sans bail du scheduler ni contrôle du nom CapCut réel. Cet appel et cette voie ont été supprimés; l’import explicite conserve son aperçu et sa confirmation. Le module restant ne découvre que la racine source en lecture seule.
- **Pas encore livré** : le coordinateur idempotent, l’affichage automatique des sept identités dans la bibliothèque SQLite, l’import d’identité uniquement, l’actualisation automatique au changement de source et la migration initiale. Aucune opération d’import ou de création n’a été lancée pendant cette tranche. Le statut de blocage « coordinateur pas prêt » est temporaire et doit céder la place au coordinateur décrit ci-dessous, pas devenir le comportement cible.

La capacité actuelle ne garantit donc pas encore le même contenu visible dans les deux bibliothèques. Le parcours intégré présente l’audit et bloque honnêtement les écritures; la synchronisation automatique reste le prochain lot obligatoire.

## 1. Décision CTO

Le problème principal ne se résout pas par un nouveau bouton ou des libellés plus clairs. La création est actuellement répartie entre trois opérations différentes : importer un projet Studio/D1, créer un dossier documentaire pour un projet Desktop déjà existant, et créer un nouveau projet par un script générique. Ces opérations écrivent dans des stockages différents et n’ont pas encore de coordinateur commun.

La cible est **un seul parcours métier « Créer un projet »** présent dans le mode natif et `/tools`, servi par un coordinateur unique. L’utilisateur ne choisit jamais `projectId`, `folderId`, révision, D1 ou chemin SQLite. Le coordinateur attribue et vérifie l’identité, puis les interfaces montrent le même total à partir du registre canonique `project/`.

Un projet n’est annoncé comme prêt qu’après vérification de son identité et de ses projections. Pendant une opération interrompue, les deux interfaces affichent le même projet canonique avec l’état « Création à reprendre » ou « Synchronisation en cours »; elles ne prétendent pas que les stockages secondaires sont à jour.

### Avis CTO sur la notion de « toujours pareil »

CapCut, le système de fichiers, D1 et SQLite ne partagent pas une transaction ACID. Une panne peut survenir entre deux écritures. Garantir que chacun de ces stockages a physiquement le même nombre à chaque milliseconde et malgré une panne est irréalisable sans déplacer toutes les autorités dans un seul stockage.

La garantie durable proposée est donc :

1. `project/` est l’autorité commune du total et des identités.
2. `/tools` et Desktop lisent leur liste et leur total depuis le même instantané canonique.
3. Chaque projet expose l’état vérifié de ses projections D1, SQLite et CapCut.
4. La création est journalisée, idempotente et reprise sous le même `operationId`.
5. Aucun écran ne montre « synchronisé » si un participant est indisponible, ancien, divergent ou en reprise.

Le total visible sera ainsi cohérent partout; l’état par stockage rendra toute projection encore en cours explicite au lieu de fabriquer une fausse parité.

## 2. Constats du dépôt à corriger

### 2.1 Parcours natif actuel

- L’écran natif **Projets** projette maintenant automatiquement les identités de `project/` et Studio/D1. Il affiche les projets actifs et archivés, le titre CapCut observé et l’état exact de chaque liaison. La capture antérieure « Projets et contexte actif » reflète l’ancienne bibliothèque métier SQLite, vide; elle ne prouvait pas que le registre canonique était vide. Les lignes d’identité ne deviennent pas des projets métier natifs et n’activent pas encore les opérations qui exigent une révision native.
- **Dossiers et prompts** consulte les documents et sait préparer un dossier local pour un projet Desktop déjà actif dont le `projectId`, le `draftId` et les titres CapCut sont vérifiés. Cette opération ne crée pas la paire Studio/CapCut et ne synchronise pas le registre source.
- L’action historique **Créer un projet complet dans Desktop** se trouve dans le catalogue générique Scripts et apparaît aussi comme action native du module Dossiers. Elle demande un formulaire de paramètres, un précontrôle, une confirmation et démarre un parcours propre à SQLite/AppData/CapCut. Sa description la marque suspendue pour les agents, mais l’action reste déclarée dans le catalogue GUI.
- L’import D1 et l’import des dossiers de production sont deux parcours distincts. Un dossier importé dans AppData est un cache/copie de consultation, pas une synchronisation continue du registre source.
- La racine canonique est recherchée avec `TRACK_CONTENT_PROJECT_ROOT`, puis dans les ancêtres du manifeste compilé et du répertoire courant; `AGENTS.md` et `Index.md` doivent confirmer la racine. Le dépôt local est résolu sans copier ses dossiers. Une distribution installée devra fournir explicitement le chemin du dépôt source si le manifeste compilé ne peut plus le retrouver.

Sources de référence : [écran Projets et import](./../src/app.rs), [écran Dossiers](./../src/app/dossier_ui.rs), [catalogue de scripts](../../../tools/agent-script-registry.mjs), [plan de parité](./project-registry-sync-plan.md).

### 2.2 Comparaison avec `/tools`

Le gestionnaire web présente un assistant en cinq étapes : objectif, sources, opérations, sortie/plan et CapCut. Il offre une progression et une confirmation métier compréhensibles. Il a néanmoins deux défauts à ne pas recopier : le titre n’est demandé qu’à la dernière étape et l’objectif initial est prérempli avec « réutiliser un projet existant ». En outre, son assistant crée Studio/CapCut et laisse le dossier canonique à un autre parcours.

La cible conserve la progression guidée du web, mais remet l’identité du projet au début, rend la planification créative facultative, distingue l’import de la création et fait passer les deux interfaces par le même coordinateur.

### 2.3 État initial déjà observé

Lors de l’audit du **4 octobre 2026** :

- `project/` : 7 dossiers-projets; `Index.md` : 7 entrées.
- Studio/D1 : 7 projets, dont 6 actifs et 1 archivé.
- SQLite Desktop et cache documentaire Desktop : 0 projet.
- CapCut : 25 brouillons; 6 des 7 identifiants CapCut du registre sont trouvés.
- Le projet `00000003` présente un conflit de titre entre le registre/Studio/`draft_content.json.name` et `draft_meta_info.json`/inventaire CapCut.

Le plan de création ne doit pas masquer ces écarts ni ajouter un huitième projet avant que le registre Desktop soit réconcilié.

Depuis cette photographie initiale, la projection d’identités Desktop a été livrée : SQLite et l’écran **Projets** exposent les sept identités (6 actives, 1 archivée), la fenêtre lance la synchronisation au démarrage puis toutes les 60 secondes, et les commandes agent `projects list`, `projects show` et `agent context` rafraîchissent avant de répondre. `00000003` reste bloqué sur le titre CapCut divergent; `00000004` reste archivé avec son brouillon absent. Les sept entrées ont `native_business_available=false`; cette livraison ne copie ni les révisions/historiques métier ni les dossiers documents vers le cache AppData. Le coordinateur commun pour les mutations et l’acceptation en fenêtre restent à faire, comme détaillé dans le [plan de parité](./project-registry-sync-plan.md).

## 3. Modèle métier et vocabulaire

### 3.1 Définitions visibles dans l’application

- **Projet** : une production Track Content, comptée une seule fois dans le total canonique.
- **Dossier du projet** : ses documents et médias éditoriaux, identifiés par le `folderId` numérique. Ce n’est pas un projet supplémentaire.
- **Projet CapCut lié** : le brouillon local utilisé par cette production, identifié par son `draftId`.
- **Importer / réconcilier** : rattacher des projets existants à la bibliothèque Desktop en comparant leurs identités. Ce n’est pas créer de nouveaux projets.
- **Créer un projet** : réserver une identité unique, créer ou vérifier son brouillon CapCut, créer le dossier canonique et mettre à jour les projections Studio/D1 et SQLite.

Les termes techniques `projectId`, `draftId`, D1, SQLite, révision et empreinte restent dans une section « Détails techniques » et dans les diagnostics copiables.

### 3.2 Invariants de création

1. Une nouvelle production obtient exactement un `folderId` numérique, un `projectId` coordonné, un titre exact et un seul `draftId` CapCut.
2. Le `folderId` est calculé depuis le compteur canonique et les identifiants effectivement utilisés; un trou n’est pas réutilisé.
3. Le `projectId` est attribué par le coordinateur selon le contrat canonique; aucune interface ne le calcule depuis le titre ni ne génère sa propre variante.
4. Pour un nouveau projet actif, le titre Studio, le titre du dossier et le titre CapCut lié sont strictement identiques. Un projet CapCut existant déjà lié à un autre projet n’est jamais proposé.
5. Le projet archivé demeure compté. Une exception CapCut archivée ne devient pas une nouvelle création.
6. Les projets CapCut non liés restent hors du total Track Content.
7. Les créations et reprises portent un `operationId` idempotent et un reçu qui permet de savoir quelles étapes ont été validées.
8. Les interfaces affichent le total depuis le registre canonique. SQLite ou D1 ne devient pas un compteur concurrent.

## 4. Organisation de la navigation native

### 4.1 Écran de premier niveau « Projets »

Remplacer l’écran technique « Projets et contexte actif » par une bibliothèque compréhensible :

- titre **Projets**;
- compte commun, par exemple **7 projets · 6 actifs · 1 archivé**;
- état du registre avec date du dernier contrôle;
- bouton primaire **Créer un projet**;
- bouton secondaire **Ouvrir un projet** (ouverture depuis la liste);
- action secondaire **Réconcilier des projets existants** uniquement quand une source/import est à traiter;
- liste avec titre, état actif/archivé, statut de synchronisation et projet CapCut lié;
- recherche, tri et filtres dans la même bibliothèque.

Ne pas présenter « Importer D1 » comme porte d’entrée normale d’un utilisateur. Le D1 est une dépendance technique; le parcours doit parler de « projets existants à réconcilier ».

### 4.2 Écran du projet sélectionné

L’ouverture d’un projet affiche un espace de travail avec :

- **Vue d’ensemble** : brief, statut, prochain pas, liaison CapCut;
- **Plan de production** : intention et étapes;
- **Dossiers et prompts** : documents du projet sélectionné;
- **Outils** : opérations disponibles;
- **Historique** : opérations/reçus.

Le module **Dossiers et prompts** devient un espace du projet courant, pas un endroit où l’utilisateur cherche à créer une nouvelle production.

### 4.3 Retrait de l’action native ambiguë

Avant le déploiement du coordinateur :

- retirer l’action historique `desktop.project-dossier-create` des raccourcis GUI visibles et du catalogue sélectionnable;
- conserver son runner pour la reprise et la récupération de projets déjà créés;
- refuser son exécution pour une nouvelle identité tant qu’elle n’est pas routée vers le coordinateur commun;
- remplacer l’action de création de dossier par **Préparer le dossier du projet ouvert**, avec texte explicite « le projet et sa liaison existent déjà ».

Après intégration, aucune création ne doit rester cachée dans **Scripts agents**. Ce module garde les outils techniques; le parcours projet reste dans **Projets**.

## 5. Parcours utilisateur cible

### Étape 0 — Vérification automatique du registre

À l’ouverture de **Projets**, au retour depuis `/tools`, avant de créer ou d’ouvrir un projet, le client demande un instantané du coordinateur. Quand la bibliothèque est visible, une vérification périodique est déclenchée au plus toutes les 30 secondes; un watcher sur le dossier source déclenche également une relecture après stabilisation des écritures.

L’utilisateur voit un bandeau concis :

- **À jour** : `project/` et les projections répondent et leurs révisions concordent;
- **Synchronisation en cours** : une opération connue est en cours;
- **À reprendre** : une opération interrompue existe, avec le bouton de reprise;
- **Divergence** : les différences exactes sont consultables et aucune mutation d’identité n’est permise;
- **Non vérifié** : une dépendance ou la racine canonique est inaccessible; la dernière vérification réussie reste datée.

Une erreur réseau ne doit jamais s’afficher comme une liste vide ou un registre à jour.

### Étape 1 — Nommer le projet

Question principale : **« Quel est le titre exact de ce projet ? »**

- titre requis, limité selon le contrat commun;
- champ Sujet/brief facultatif;
- niche, format, canal ou style restent « À préciser » si inconnus;
- aucune demande de `projectId`, `draftId`, dossier, chemin ou révision;
- aucun objectif prérempli qui oriente la création vers la réutilisation.

Le titre est affiché tôt pour que l’utilisateur sache ce qu’il est en train de créer.

### Étape 2 — Choisir le démarrage CapCut et, facultativement, planifier

Deux choix simples :

1. **Lier un brouillon CapCut existant** : montrer uniquement les brouillons disponibles dont le titre correspond exactement; afficher pourquoi un brouillon est exclu.
2. **Créer un brouillon CapCut vide** : le brouillon n’est créé qu’après la confirmation finale; CapCut fermé, service et modèle requis sont vérifiés avant le travail.

Le titre CapCut exact est confirmé à côté du titre Track Content. En cas de différence, proposer de corriger explicitement le titre ou de revenir au choix; aucune correction automatique.

Un volet optionnel **Préparer le plan de production maintenant** peut recueillir l’objectif, les sources prévues, les opérations, le format, le canal et la durée. Les choix « Je ne sais pas encore »/« À définir » sont valides. Cette partie ne bloque pas la création et peut être complétée dans le projet après ouverture. Elle réutilise les types web existants sans enregistrer une classification inventée.

### Étape 3 — Vérifier et confirmer

Récapitulatif en langage utilisateur :

- titre exact;
- brouillon choisi ou brouillon vide à créer;
- plan facultatif renseigné ou laissé à définir;
- emplacement canonique configuré et statut du registre;
- actions que le système va effectuer.

Le `folderId` calculé peut être présenté comme information de suivi. Les IDs techniques restent repliés. Le bouton est **Créer et ouvrir le projet**; aucune seconde confirmation générique « confirmer l’écriture » n’est requise si ce clic est déjà le consentement visible.

### Étape 4 — Suivre la création

Afficher la progression de l’opération, avec des étapes compréhensibles :

1. vérifier le registre, CapCut et les services;
2. réserver l’opération et les identifiants;
3. créer ou revérifier le brouillon CapCut;
4. enregistrer le projet Studio;
5. écrire `Info.md`, le plan initial, les prompts de base, `users.md` et l’Index généré;
6. actualiser la projection Desktop;
7. relire les identités et produire le reçu de synchronisation.

Si un service échoue, l’écran conserve le nom du projet, l’`operationId`, la dernière étape réussie et l’action **Reprendre la création**. Il ne propose pas de relancer avec une nouvelle identité ni de supprimer automatiquement un brouillon partiel.

### Étape 5 — Arriver dans le projet

À la réussite, ouvrir automatiquement la vue d’ensemble du projet. Montrer :

- **Projet créé et synchronisé** avec l’heure du reçu;
- le titre et l’état de la liaison CapCut;
- boutons **Compléter le brief**, **Ouvrir les dossiers et prompts**, **Ouvrir CapCut** si l’action sûre existe;
- prochaine étape recommandée, sans imposer la génération média.

Le projet est immédiatement présent dans le même total natif et web, sous le même titre, `folderId`, `projectId` et `draftId`.

## 6. Coordinateur commun et contrat technique

### 6.1 Une seule autorité d’écriture

Faire évoluer le gestionnaire projet existant pour qu’il expose un service métier versionné. Le service conserve les responsabilités d’orchestration déjà dans `project-dossier-manager` et appelle les API de domaine existantes pour Studio/D1 et CapCut. Le natif ne modifie pas directement les tables SQLite/D1 ou les fichiers JSON CapCut.

Le choix de transport doit respecter le runtime local déjà qualifié pour `/tools` :

- `/tools` appelle le service par une route serveur du dépôt;
- Desktop soumet une requête JSON fermée au même service local compatible, ou par l’adaptateur allowlisté qui appelle exactement ce service;
- le service confirme l’identité, le protocole, les chemins, les capacités et la session avant une écriture;
- aucun shell libre, JavaScript injecté ou endpoint externe n’est accepté.

Si le service commun n’est pas disponible, les deux interfaces peuvent consulter un instantané mis en cache avec âge/empreinte, mais elles bloquent les opérations d’identité et affichent **Non vérifié**.

### 6.2 Contrat de demande v1

Champs envisagés :

- `schemaVersion`;
- `requestId` idempotent fourni ou réutilisé lors d’une reprise;
- `expectedRegistryRevision`;
- `title`;
- `capcutMode`: `existing` ou `create-empty`;
- `draftId` obligatoire seulement avec `existing`;
- `productionIntent` facultatif, versionné et validé par le domaine.

Le client ne transmet pas `folderId` ni `projectId`. Le coordinateur les calcule et refuse une révision attendue périmée, un titre invalide, un doublon, une liaison utilisée ou un brouillon au titre différent.

### 6.3 Contrat de réponse v1

Retourner au minimum :

- état durable d’opération : `pending`, `running`, `partially_applied`, `committed` ou `needs_resolution`;
- `operationId`, `folderId`, `projectId`, `draftId` lorsqu’ils existent;
- révision/empreinte canonique attendue et observée;
- étapes achevées, prochaine étape et erreurs structurées;
- reçus des participants et compte canonique;
- action autorisée : reprendre, actualiser, examiner l’écart.

Un précontrôle refusé avant toute écriture renvoie `blocked` dans son résultat, sans fabriquer une opération durable. Les états d’audit restent distincts (`in_sync`, `divergent`, `unverified`) et ne remplacent pas l’état du journal d’opération. Les libellés UI « Synchronisation en cours », « Création à reprendre » et « Conflit à résoudre » sont dérivés respectivement de `running`, `partially_applied` et `needs_resolution`.

### 6.4 Reprise transactionnelle

Une transaction ACID multi-système n’est pas disponible. Mettre en place une saga persistante, sans promettre une mise à jour atomique de D1, SQLite, du système de fichiers et de CapCut :

1. faire un précontrôle complet et acquérir `project-registry-write` et les verrous de brouillon requis;
2. écrire le journal d’opération à l’état `pending`, avec un ID idempotent et la révision canonique;
3. créer/vérifier le brouillon CapCut ou confirmer la cible existante;
4. créer le projet Studio via l’API, avec le même `projectId`/titre/lien;
5. créer/compléter le dossier canonique et régénérer les vues autorisées;
6. actualiser SQLite comme projection et attacher le cache documentaire au dossier canonique;
7. relire tous les participants, inscrire leur reçu et publier `committed` seulement si les identités concordent.

Transitions autorisées : `pending → running`; `running → committed` si chaque participant est relu et vérifié; `running → partially_applied` si au moins une écriture est confirmée et une autre reste à faire; `partially_applied → running` au rejeu du même `operationId`; tout conflit qu’une reprise automatique ne peut pas trancher devient `needs_resolution`. Une panne avant toute écriture peut rester `pending` ou être refusée avant journalisation. Chaque étape garde son propre état, empreinte, horodatage et reçu.

Chaque étape déjà réussie est reconnue au rejeu. Les projections/cache Desktop restent étiquetées **non synchronisés** tant que le reçu final n’est pas inscrit. Une écriture partielle reste visible comme opération à reprendre; le système ne supprime pas un projet CapCut pour simuler un rollback. Le total affiché reste issu du même instantané canonique dans les deux interfaces; les détails par stockage montrent toute étape en attente.

### 6.5 Accès à `project/` et cache Desktop

- Ajouter un réglage unique **Dossier du registre de projets** qui persiste le chemin absolu de la racine contenant `project/`.
- À la configuration, canoniser le chemin, vérifier `Index.md`, les dossiers numériques et la lecture de `Info.md`; montrer le chemin complet dans les détails.
- Ne pas inférer durablement la racine depuis `current_dir()` dans une installation distribuée.
- Le code natif lit la source canonique directement pour le total et la liste. `%LOCALAPPDATA%` conserve SQLite, journaux, reçus, résultats et caches techniques, sans constituer un deuxième registre.
- Si des fichiers sont mis en cache, vérifier leur empreinte; afficher la révision servie et l’état frais/ancien. Ne pas qualifier les copies actuelles de synchronisées sans comparaison.

## 7. États UI et règles de blocage

| État de machine | Texte UI | Lecture/consultation | Création ou mutation d’identité |
|---|---|---|---|
| `in_sync` | À jour · vérifié à … | Oui | Oui, après nouveau précontrôle |
| `pending` | Demande prête / création en attente | Oui | Démarrer ou reprendre la demande existante seulement |
| `running` | Synchronisation en cours | Oui, avec indicateur | Non, sauf action de reprise de la même opération |
| `partially_applied` | Création à reprendre | Oui, projet marqué incomplet | Reprendre cette opération seulement |
| `divergent` | Écart à examiner | Oui, écarts visibles | Non |
| `needs_resolution` | Identités contradictoires | Oui, détails copiables | Non; décision explicite requise |
| `unverified` | Source ou service indisponible | Dernier cache daté, clairement ancien | Non |

La source absente n’est pas interprétée comme zéro projet. Un inventaire vide n’est accepté que si sa lecture a réussi et que son contrat confirme explicitement zéro projet.

## 8. Migration de l’état initial

La migration initiale est un parcours de réconciliation, pas la création de sept nouvelles identités.

1. Exécuter l’audit canonique en lecture seule et vérifier les services/racines.
2. Afficher 7 entrées source et Studio, 0 SQLite/caches Desktop, les états actif/archivé et chaque correspondance CapCut.
3. Examiner `00000003` : présenter les valeurs observées par fichier/service; ne renommer aucun champ sans décision explicite fondée sur la valeur à conserver.
4. Générer un aperçu de synchronisation sans écriture, en montrant chaque `projectId`, titre, `draftId`, archive et action prévue.
5. Après résolution des conflits bloquants, importer les sept identités existantes dans la projection SQLite au moyen du coordinateur. Préserver archives, révisions, opérations et historiques existants.
6. Lire les documents depuis `project/`; ne pas copier silencieusement tout l’arbre dans un cache AppData pour donner l’impression d’une synchronisation.
7. Réauditer, comparer les empreintes et enregistrer le reçu initial du Desktop.
8. Autoriser **Créer un projet** seulement quand la règle de parité est réauditable; toute exception d’archive doit être enregistrée et visible.

La migration est annulée/arrêtée avant écriture si le précontrôle voit un doublon, un `projectId` inattendu, un CapCut lié ailleurs, un titre ambigu, une API hors ligne ou un changement d’empreinte.

## 9. Plan de réalisation par phases

### Phase 0 — Bloquer les écritures divergentes et clarifier la navigation

**Travail**

- masquer/refuser la création historique Desktop non coordonnée dans les raccourcis et scripts exécutables;
- préserver ses reçus et son code de reprise;
- clarifier les états vides de Projets et Dossiers;
- distinguer textuellement « créer un projet », « réconcilier des projets existants » et « préparer les documents du projet ouvert »;
- inventorier tous les points d’entrée de création dans `/tools`, Desktop, CLI et registre agent.

**Critère de sortie** : aucune action visible ne peut créer une nouvelle identité uniquement dans SQLite/AppData ou uniquement dans D1; chaque action porte un libellé qui décrit son résultat réel.

### Phase 1 — Contrat canonique, racine et état de synchronisation

**Travail**

- stabiliser les schémas `RegistrySnapshot`, `ProjectIdentity`, `RegistryAudit` et leurs versions;
- générer une révision déterministe depuis les dossiers numériques triés et les champs d’identité canonique;
- persister la racine canonique et vérifier les protocoles/capacités des services locaux;
- distinguer `in_sync`, `divergent`, `unverified` et les états d’opération;
- exposer le total commun, actif/archivé, l’heure du dernier contrôle, l’âge du cache et les écarts;
- déclencher les contrôles au démarrage, à l’ouverture, avant mutation, au retour entre modes, après mutation, à l’actualisation et au plus toutes les 30 secondes quand la vue est active;
- relire les changements détectés par le watcher après stabilisation et comparer l’empreinte.

**Critère de sortie** : une racine inaccessible, un service périmé, une divergence ou un cache sans reçu final ne peut jamais afficher « À jour »; les deux modes affichent le même total canonique.

### Phase 2 — Résoudre et migrer l’inventaire initial

**Travail**

- fournir un écran/rapport d’aperçu de réconciliation des sept dossiers existants;
- traiter explicitement le conflit `00000003` et les projets archivés sans brouillon;
- importer la projection des identités dans SQLite Desktop via l’API/coordinateur;
- attacher la lecture des dossiers source sans duplication silencieuse;
- conserver les données métier/history déjà présentes dans chaque stockage.

**Critère de sortie** : sept identités communes visibles dans les deux modes, compte actif/archivé conforme, chaque projection soit vérifiée soit dotée d’une exception documentée; audit vert avant d’activer les nouvelles créations.

### Phase 3 — Construire le coordinateur idempotent

**Travail**

- extraire le gestionnaire existant en service métier commun aux routes web et au natif;
- définir requests/responses v1 fermées et reçus;
- mettre en place journal durable, `operationId`, lock `project-registry-write`, locks CapCut et vérification de révision;
- réutiliser API Studio/D1, API CapCut, gestionnaire de dossiers et scheduler; pas d’écriture SQL ad hoc;
- implémenter `preflight`, `create`, `status`, `resume` et `reconcile`;
- injecter des interruptions à chaque frontière d’étape pour confirmer la reprise sans doublons;
- afficher `partially_applied` ou `needs_resolution` avec un diagnostic copiable.

**Critère de sortie** : deux demandes répétées avec le même `requestId` rendent le même projet et la même liaison; une panne n’oblige pas à créer une seconde entité et ne perd pas l’étape accomplie. Le journal expose les états `pending`, `running`, `partially_applied`, `committed` et `needs_resolution`; aucun cache n’est présenté synchronisé avant le reçu final.

### Phase 4 — Refaire le parcours de création natif

**Travail**

- faire de Projets la porte d’entrée avec compte et statut canoniques;
- ajouter l’assistant des étapes §5, titres au début et planification facultative;
- préremplir le brouillon CapCut admissible seulement après vérification; aucun choix par approximation;
- montrer le récapitulatif des écritures et un seul bouton final;
- remplacer le formulaire générique de scripts par un parcours métier;
- ajouter progression, reçu, erreur actionnable, reprise et ouverture du projet;
- déplacer Dossiers et prompts à l’intérieur du contexte projet sélectionné.

**Critère de sortie** : sans connaître les IDs internes ni le catalogue Scripts, un utilisateur peut créer un projet depuis Projets, le voir immédiatement dans la bibliothèque canonique et comprendre l’étape suivante.

### Phase 5 — Raccorder `/tools` au même coordinateur

**Travail**

- faire appeler le même contrat de création depuis l’assistant web;
- supprimer les écritures d’identité directes concurrentes du gestionnaire UI;
- demander le titre au début et remplacer l’objectif par défaut biaisé par « À définir »;
- conserver les options de planification détaillée derrière une étape facultative;
- afficher les mêmes statuts, total, reçus et reprise que Desktop;
- migrer les entrées script/agent vers le contrat commun et actualiser les consignes de l’agent.

**Critère de sortie** : création native puis ouverture dans `/tools`, et création web puis ouverture dans le natif, produisent une seule identité, une seule liaison et le même reçu.

### Phase 6 — Durcir le suivi et les conflits

**Travail**

- couvrir modification externe d’`Info.md`, changement du titre CapCut, perte de service, arrêt de Desktop, conflit de cache, doublons et restauration;
- ajouter reprise explicite des opérations et vues de diagnostic avec les deux valeurs comparées;
- empêcher les écrans en arrière-plan de déclarer un instantané frais après expiration;
- mesurer la fréquence des écarts et le temps de rattrapage avec timestamps d’opération, sans inventer de durée estimée après coup.

**Critère de sortie** : chaque panne mène à un état non vérifié/divergent clair, jamais à une création bis ni à une confirmation de synchronisation mensongère.

### Phase 7 — Validation d’usage et livraison

**Travail**

- vérifier les scénarios clavier/souris, navigation retour/annulation, accessibilité du wizard, erreurs et écrans étroits;
- faire une revue de compréhension avec des tâches sans consigne : créer un projet CapCut vide, lier un brouillon exact, ouvrir un projet, réconcilier un projet existant, reprendre une création interrompue;
- inspecter les deux interfaces dans la même session, puis redémarrer Desktop et `/tools` et revérifier le reçu;
- confirmer le binaire, le catalogue, le registre agent, les aides contextuelles et les documents de développement;
- ne publier la parité complète qu’après un audit vert et les parcours croisés de bout en bout.

**Critère de sortie** : l’utilisateur n’a pas besoin d’un terminal, d’un identifiant, d’un import en deux endroits ni d’une explication verbale pour créer ou retrouver son projet.

## 10. Matrice de validation à réaliser pendant l’implémentation

| Scénario | Résultat exigé |
|---|---|
| Nouvelle création depuis Desktop | Un dossier, un `projectId`, un `draftId`; projet présent dans `/tools` et Desktop avec un reçu identique |
| Nouvelle création depuis `/tools` | Même résultat dans le natif; aucun deuxième identifiant ou dossier |
| Brouillon CapCut existant au titre exact et libre | Liaison unique réutilisée, sans création d’un second brouillon |
| Titre différent ou brouillon déjà lié | Blocage avant écriture, raison explicite et choix de retour |
| Services/racine indisponibles | `unverified`, dernier état daté, création bloquée |
| Interruption après CapCut ou Studio | `partially_applied`, reprise avec le même `operationId`, aucune copie/doublon; cache non synchronisé jusqu’au reçu final |
| Changement externe du registre pendant le wizard | L’ancien précontrôle est invalidé; recalcul avant confirmation |
| Projet archivé | Il reste dans le total; restaurer/relier garde la même identité |
| Doublon de `projectId`, `draftId` ou dossier | `conflict`; aucune Map ne choisit arbitrairement un propriétaire |
| Index obsolète mais identité source cohérente | Recalcul contrôlé de la vue générée, puis nouvel audit |
| Conflit de titre `00000003` | Détail des valeurs observées; aucune correction automatique |
| Clics répétés / double soumission | Même requête idempotente; une seule entité créée |

Les essais utilisent des données synthétiques et des copies CapCut temporaires contrôlées. Ils ne modifient pas les projets utilisateur et ne créent pas de copie du dépôt comme environnement de travail.

## 11. Risques et décisions bloquantes

- **`project/` absent ou ambigu en installation** : création bloquée jusqu’à sélection/validation d’une racine canonique; ne pas retomber silencieusement sur AppData.
- **Contradiction `00000003`** : arbitrage explicite nécessaire avant de qualifier le registre comme prêt.
- **Service CapCut ou CapCut ouvert** : montrer le prérequis et son diagnostic avant la confirmation finale; aucun rendu ou écriture coûteuse avant le précontrôle.
- **Générateurs d’identifiants concurrents** : retirer UUID web et hash natif des chemins autonomes; seule l’identité émise par le coordinateur est persistée.
- **Cache documentaire historique** : considérer l’existant comme import/cache avec empreinte; ne pas écraser les révisions divergentes pendant le raccordement.
- **Coupure durant la saga** : préserver les écritures confirmées, verrouiller les nouvelles créations concurrentes sur ce registre et offrir la reprise.
- **Écart temporaire entre stockages** : le total UI reste fondé sur l’instantané canonique et les projections indiquent leur état; ne pas annoncer une atomicité distribuée inexistante.
- **Action historique dans l’interface** : la masquer/refuser avant le coordinateur commun; une règle écrite pour les agents seule ne protège pas le parcours utilisateur.

## 12. Hors périmètre de ce plan

- réécrire l’historique des opérations, les résultats média, D1, IndexedDB ou SQLite;
- modifier des titres, archives, brouillons ou pistes CapCut existants sans décision explicite;
- rendre les 18 modules natifs complets;
- modifier ou investir dans `/studio`;
- transformer une erreur de synchronisation en import automatique approximatif;
- changer CapCut ou les outils vidéo retenus.

## 13. Ordre de priorité recommandé

1. Empêcher les créations natives non canoniques et clarifier le vocabulaire.
2. Configurer et surveiller la racine réelle `project/`; rendre l’état machine fiable.
3. Réconcilier les sept projets existants et traiter les conflits explicites.
4. Implémenter le coordinateur et la reprise idempotente.
5. Construire l’assistant natif métier.
6. Faire utiliser le même contrat par `/tools` et les agents.
7. Qualifier les parcours croisés et la fenêtre avant d’annoncer la parité.

**Conclusion CTO :** la simplification visible doit s’appuyer sur une simplification du modèle de commande. Une seule création métier et une seule identité coordonnée rendront le natif compréhensible; des contrôles périodiques, à eux seuls, ne peuvent pas garantir cette cohérence.
