# Plan de réalisation — Desktop natif et `/tools` intégré

> **État au 22 novembre 2026 : plan historique.** L’intégration de `/tools` au logiciel Desktop a été retirée. Démarrer `pnpm dev` manuellement à la racine du dépôt et utiliser `http://127.0.0.1:3100/tools` dans un navigateur. Les sections suivantes décrivent les décisions et preuves datées de l’ancienne intégration.

**Mise à jour du 24 octobre 2026 :** Navigateur est l’écran de base partagé par le navigateur de sessions, Outils web et HyperFrames Studio. Outils et HyperFrames utilisent des profils CEF distincts; le Studio de montage conserve son lecteur WebView2. Cette intégration remplace les écrans de premier niveau et la WebView2 uniquement pour ces deux surfaces. Les décisions et validations historiques ci-dessous décrivent leur état à la date indiquée; voir l’[audit d’unification](interface-ui-ux-reference.md).

Date de décision : **3 octobre 2026**. Version du plan : **1.4**, mise à jour le 7 octobre 2026 pour distinguer les favoris de la navigation Sites et du catalogue d’agent.

**Statut au 4 octobre 2026 : première tranche de code livrée; jalon quotidien non encore accepté.** Le Desktop expose `/tools`, partage une seule WebView active avec Sites, vérifie une session de développement/D1 local et attend une confirmation de sauvegarde avant de quitter Tools. Le shell contient maintenant un sélecteur toujours visible « Atelier natif / Outils web » et restaure le dernier écran natif utilisé pendant la session courante. Ce choix d’écran n’est pas enregistré entre les lancements. Le helper s’attache à une instance compatible, refuse de tuer une application inconnue sur le port et tolère l’indisponibilité de services facultatifs. Les contrats et la conversion Reuse sont validés sur tests/fixtures synthétiques; l’interface Windows, le lancement réel des services, les documents dans la WebView et le parcours quotidien avec un brouillon exact restent à vérifier. Le statut détaillé est maintenu dans [desktop-hybrid-validation.md](desktop-hybrid-validation.md).

**Mise à jour navigateur du 10 octobre 2026 :** l’ancienne WebView partagée de Sites a été remplacée par CEF 154 / Chromium 154, avec une BrowserView native enfant dans Sites; Outils web garde Wry/WebView2. Le runtime CEF sandboxé et le binaire natif compilent, et l’assembleur recopie les ressources. L’ouverture visuelle, la saisie/presse-papiers, la connexion Google et les extensions doivent encore être qualifiées dans une vraie fenêtre. Voir [Sites et médias](sites-integration.md) et [le compte rendu](../../../memory/2026-10-09/google-flow-login-browser.md).

**Section locale ajoutée le 12 octobre 2026 :** HyperFrames Studio s’ouvre dans sa propre surface WebView2 sur `http://localhost:3002/`, avec profil persistant distinct. Le logiciel vérifie le serveur sans le démarrer ni l’arrêter; la nouvelle destination est exposée dans `browser cdp` seulement lorsqu’elle est ouverte.

**Mise à jour HyperFrames Studio du 22 octobre 2026 :** la commande explicite « Démarrer » peut initialiser l’espace vide `production/hyperframes` du projet canonique actif via le CLI embarqué, puis lancer son aperçu persistant sur le port 3002. Les commandes de navigation et de rafraîchissement restent dans le bandeau natif. Desktop ne termine pas le serveur à la fermeture. Voir la [référence UI](interface-ui-ux-reference.md#hyperframes-studio--commandes-de-navigation-et-démarrage--22-octobre-2026) et la [maquette](../../../design/native-desktop-mockups/hyperframes-studio-controls-2026-10-22/README.md).

Le mandat est de conserver le travail natif, utiliser l’interface `/tools` dans le logiciel Windows et poursuivre les améliorations dans le worktree choisi. Les ports sont configurés dans le `.env` racine de chaque worktree; les profils locaux sont isolés et le scheduler de ressources reste partagé. L’intégration ne dépend pas de la parité complète des 18 modules ni d’un installateur universel.

Le plan d’évolution de la coque native et des panneaux gauche/droit/bas est détaillé dans [desktop-panel-layout-plan.md](desktop-panel-layout-plan.md). Il complète ce plan sans modifier les contrats de persistance ni les parcours `/tools` et Sites.

## 1. Résultat attendu et limites du premier jalon

Track Content Desktop conserve sa fenêtre Rust/eframe/egui. Elle présente deux destinations explicites : **« Atelier natif »** pour les écrans actuels et **« Outils web »** pour `/tools` dans une WebView2 intégrée. Un contrôle de bascule toujours visible donne accès à ces deux modes depuis la fenêtre, sans repasser par une navigation profonde. Son choix et le dernier écran natif ne sont pas enregistrés entre les lancements. « Sites et médias » reste une destination séparée avec son gestionnaire de favoris et une navigation utilisateur HTTP/HTTPS.

Le premier jalon utilisable est atteint quand, depuis le dépôt courant, l’utilisateur peut ouvrir le logiciel, basculer en une action entre Atelier natif et `/tools`, choisir un projet après vérification de son identité commune, consulter/copier/télécharger ses documents, exécuter un parcours Reuse validé et revenir au dernier écran natif utilisé pendant la session. Après un redémarrage, les données sauvegardées restent disponibles sous leurs autorités métier; restaurer le mode, l’écran natif ou la route Tools n’est pas promis par ce lot. La route et le profil Tools restent disponibles lors des allers-retours de la session. Si les identités D1 et Desktop ne sont pas synchronisées, l’interface doit signaler l’écart et empêcher de présenter le cache natif comme à jour.

La sélection Reuse réduit le nombre de dépendances du premier parcours d’écriture : elle vérifie une transformation déterministe, un rapport et la conservation des pistes. Si aucun brouillon admissible avec légendes Pro n’est disponible, utiliser une fixture synthétique dans le dossier de validation; ne pas convertir un brouillon déjà réparé pour fabriquer une preuve. La fixture ne remplace pas l’essai utilisateur requis pour qualifier l’usage quotidien.

Le plan n’engage pas une réécriture générale de React, Redux ou SQLite, une fusion automatique des bases, une migration vers Tauri, une suppression d’anciennes distributions, ni une refonte des 18 écrans natifs. Les travaux natifs continuent après ce jalon, par parcours utile et mesuré.

## 2. Base factuelle vérifiée dans le dépôt

Les constats suivants portent sur le code et les documents consultés. Les rapports historiques restent datés; leurs tests ne sont pas présentés comme une validation de cette intégration.

| Élément | Existant observé | Conséquence pour le plan |
|---|---|---|
| Fenêtre et navigation | `main.rs` lance eframe; `app.rs` gère les écrans, onglets et `project_id` natif. La barre regroupe les destinations ouvertes, marque l’onglet actif et reste visible pendant l’affichage de `/tools`; la sélection du mode et l’écran natif de retour restent limités à la session. | Qualifier le rendu Windows et les transitions; ne pas persister le mode ou l’écran à travers les lancements dans ce lot |
| WebView | `sites.rs` construit une Wry 0.57 avec `build_as_child(frame)`, bornes et visibilité | Réutiliser le mécanisme Windows; extraire les responsabilités communes |
| Navigateurs intégrés — état du 10 octobre | Sites CEF Chrome style et Outils web WebView2 acceptent les URL HTTP/HTTPS; CDP est actif sur Outils et sur Sites seulement en mode médias, signalés par `browser cdp` | Contrôle direct des pages lorsque l’endpoint correspondant est exposé, sans allowlist ni approbation distincte |
| Téléchargements Sites | Extensions image/vidéo seulement, destination `site-downloads` | Cette politique ne convient pas aux TXT, Markdown, JSON, SRT, VTT ou ZIP de `/tools` |
| Page web | `/tools` est dynamique, appelle `requireChatGPTUser`, charge `UnifiedStudioShell` | Conserver un serveur Vinext et ses API; une simple copie HTML ne suffit pas |
| Lanceur local | `tools/dev-local.mjs`, port application 3100 par défaut; vidéo 8788, Speech 8789, dossiers 8790 | Réutiliser les services; corriger le cycle de lancement avant de l’embarquer |
| Cycle actuel | Le lanceur arrête un serveur app correspondant à son lock et surveille ses enfants; il attend les services avant de lancer l’app | Ne pas appeler aveuglément ce lanceur sur une session de production active |
| Santé web | `/api/tools/health` existe; agrège vidéo et Speech et exige l’authentification | Le réutiliser pour les capacités métier; ajouter une identité de session distincte |
| Authentification | Identité `local-dev-user` autorisée seulement avec `NODE_ENV=development` et hôte loopback | Le premier jalon est un mode développement local; il ne promet pas un mode production autonome |
| Navigation web | `parseStudioSearch`, `toolsSearch`, `toolsHref` dans `studio-session.ts` acceptent les IDs; session restaurée en `sessionStorage` | Reprendre ces noms de paramètres et donner priorité au contexte explicite |
| Persistance web | D1, IndexedDB, sauvegardes différées, conflits, caches et stores pilotés par Redux | Une WebView crée son propre profil; les données serveur et les brouillons locaux sont à distinguer |
| Persistance native | SQLite `%USERPROFILE%\.track-content\TrackContent\Desktop\track-content.db`, révisions et reçus | Conserver cette autorité; ne pas y écrire les données web directement |
| Import navigateur | Conservation brute et extraction partielle, selon l’audit d’import | Un import n’est pas une synchronisation continue entre les interfaces |
| Runtimes natifs | Les résolveurs de worker/pont cherchent `runtime/node.exe` près de la racine; certains replis PATH sont limités au debug | Un binaire Release dans le dépôt ne trouve pas forcément `native/track-content-desktop/runtime`; un résolveur explicite est requis |
| Distribution | Le packager copie `tools`, `app/domain`, les sources natives et les runtimes dans un staging; il ne copie pas toute l’application web | Le paquet historique ne peut pas être déclaré compatible `/tools` par simple ajout d’une URL |
| Validation native | La matrice du 3 octobre conserve 0/18 parités complètes démontrées | Garder les preuves existantes; mesurer séparément intégration web et parité native |

### Sources locales de référence

- [Shell natif](../src/app.rs), [démarrage](../src/main.rs), [WebView Sites](../src/sites.rs), [runtimes du pont](../src/script_bridge.rs), [worker](../src/worker.rs).
- [Route `/tools`](../../../app/tools/page.tsx), [shell web](../../../app/components/unified-studio-shell.tsx), [navigation et session](../../../app/features/studio/studio-session.ts), [authentification](../../../app/chatgpt-auth.ts).
- [Lanceur local](../../../tools/dev-local.mjs), [santé des outils](../../../app/api/tools/health/route.ts), [configuration Vinext/Cloudflare](../../../vite.config.ts), [base durable de production](../../../app/server/production-database.ts).
- [Parité actuelle](tool-parity.md), [audit des imports](import-audit-2026-10-03.md), [contrat Sites](sites-integration.md), [assemblage historique](../packaging/Build-DesktopPackage.ps1).

### Corrections aux analyses précédentes

1. **Disponibilité rapide non mesurée.** Wry existe, mais aucune durée de cette intégration n’a été mesurée. Le plan ne promet ni délai calendaire ni gain de vitesse.
2. **Session web.** La sélection de navigation est restaurée en `sessionStorage`, pas seulement en localStorage. IndexedDB et localStorage concernent aussi les caches et brouillons; le profil et l’origine restent déterminants.
3. **Santé déjà présente.** `/api/tools/health` ne doit pas être recréé sous un autre nom. Son rôle ne couvre toutefois ni l’identité de l’instance ni tous les services et stockages.
4. **Deux bases.** Passer `projectId` dans une URL ne rapproche ni les révisions, ni les propriétaires, ni les liaisons. Un rapprochement exige une relecture des deux autorités.
5. **Concurrence.** Ouvrir une page ne justifie pas de verrouiller tout le logiciel. Le verrou porte sur l’écriture réelle dans un brouillon CapCut et la politique de révision porte sur l’édition de documents.

## 3. Décisions retenues

| ID | Décision | Motif et limite |
|---|---|---|
| D01 | Conserver Rust/eframe/egui et Wry; pas de migration Tauri dans ce lot | Le shell et la WebView existent; une migration de framework n’est pas nécessaire au résultat |
| D02 | Deux modes principaux, une fenêtre, une seule WebView active; sélecteur toujours visible Atelier natif ↔ Outils web | Les parcours restent identifiables et directement accessibles; navigation restaurée en session, sans préférence de mode persistée entre lancements |
| D03 | Séparer les profils persistants Tools et Sites | Les origines, téléchargements et privilèges diffèrent; aucune copie de session Chrome/Edge |
| D04 | Mode quotidien dans le worktree choisi | Règle antérieure « pas de worktree » suspendue jusqu’à nouvel ordre depuis le 13 novembre 2026; ports dans le `.env` racine de chaque worktree, données Desktop isolées, scheduler partagé |
| D05 | Mode web local développement pour le premier jalon | Réutilise le contrat d’authentification réel; D1 local doit rester disponible et durable |
| D06 | Origine Tools fixe `http://127.0.0.1:3100` par défaut | Pas de changement automatique de port ou d’hôte qui ferait apparaître un autre stockage navigateur |
| D07 | Attacher une instance compatible avant d’en démarrer une | Respecte les services déjà utilisés et évite les redémarrages destructeurs |
| D08 | `project/` est le registre canonique commun des identités projet; D1/web et SQLite/native restent les projections et autorités de leurs données métier | Synchronisation d’identité explicite, contrôlée, idempotente et vérifiée; aucune fusion générale des données métier |
| D09 | Priorité de production à `/tools` intégré; portage natif par parcours | La parité 18/18 cesse d’être une condition préalable à l’usage hybride |
| D10 | Premier parcours métier : documents puis Reuse | Vérifie export/copie avant une écriture append-only et son reçu |
| D11 | Distribution complète reportée | Le packager actuel reste une procédure historique; son staging de sources n’est pas le cycle quotidien |
| D12 | Agents via CLI/JSON/scripts et CDP intégré; utilisateur via interfaces | CDP permanent pour Sites et Outils web; la CLI native conserve ses commandes cataloguées |
| D13 | La bascule conserve en session le dernier écran natif, la route Tools et les sélections locales propres à chaque autorité | Continuité de navigation sans fusion implicite de SQLite, D1 ou IndexedDB; la navigation n’est pas persistée entre lancements |

Ces décisions restent la cible d’architecture. Les lignes d’état des fichiers et le rapport de validation indiquent les capacités effectivement présentes; les portes d’acceptation non observées restent ouvertes.

La décision D08 remplace l’ancienne séparation des catalogues. La synchronisation effective n’est pas encore livrée : voir le [plan du registre projet commun](project-registry-sync-plan.md), qui documente le constat, le protocole retenu et les portes restantes.

## 4. Architecture cible

```mermaid
flowchart TB
  Shell["Fenêtre Rust / egui"] --> Native["Atelier natif"]
  Shell --> Host["Hôte WebView2 : une vue active"]
  Host --> Tools["Outils web : /tools local"]
  Host --> Sites["Sites : navigation HTTP/HTTPS, cinq favoris initiaux"]
  Tools --> Web["Vinext et API web depuis le dépôt"]
  Web --> D1["D1 local : projets et révisions web"]
  Tools --> Profile["Profil tools-profile : cache et brouillons"]
  Native --> SQL["SQLite Desktop : plans, révisions, reçus"]
  Shell --> Services["Gestion des instances et des processus locaux"]
  Web --> Media["Services vidéo, Speech et dossiers"]
  Native --> Scripts["Scripts et adaptateurs existants"]
  Media --> Scheduler["Scheduler partagé et verrous par ressource"]
  Scripts --> Scheduler
  Scheduler --> CapCut["Brouillon CapCut exact : écritures sérialisées"]
```

Les flèches décrivent des responsabilités, pas un accès libre depuis une page à Rust ou aux fichiers. Le schéma n’installe pas un pont de mutation.

### 4.1 Responsabilités proposées

Les chemins suivants sont les propositions initiales du plan; leur état courant est précisé ici :

| Emplacement proposé | Responsabilité |
|---|---|
| `src/webview_host.rs` | **Créé** : propriétaire commun d’une seule WebView active; Sites et Tools gardent leurs profils/contextes distincts. |
| `src/tools_web_workspace.rs` | **Créé** : écran `/tools`, origine/route fixes, contrôle de session, téléchargement allowlisté, événements de sauvegarde et reprise de page. |
| `src/local_session.rs` | **Non extrait** : la session de développement reste dans `tools/dev-local.mjs` et `tools_web_workspace.rs`; découpage ultérieur si le cycle prend de l’ampleur. |
| `src/runtime_paths.rs` | Résolution cohérente du dépôt, des runtimes et ressources en développement; conserver le mode installé existant |
| `tools/dev-local.mjs` | **Adapté** : attachement compatible, refus fail-closed des ports app inconnus, services optionnels dégradés et arrêt limité aux enfants possédés. |
| `docs/desktop-hybrid-validation.md` | **À maintenir avec cette tranche** : validations réellement exécutées et limites visuelles/métier restantes. |

`sites.rs` conserve son catalogue et ses demandes métier. `app.rs` raccorde les écrans sans absorber la logique réseau ou de lancement. Les services de montage et rendus restent dans leurs adaptateurs actuels.

Tout nouvel adaptateur JS réutilisable est déclaré dans le registre agent, `package.json` et le guide vidéo, avec ses ressources et sa politique d’exécution. Les nouvelles commandes Rust restent dans le catalogue/documentation natifs. Les noms de commandes futures ne doivent pas être appelés avant d’être exposés par la CLI.

### 4.2 Interface et états

**Implémenté dans la source :** la barre supérieure Outils web expose l’action « Démarrer ou vérifier /tools », l’ouverture des téléchargements, un bouton de rechargement après sauvegarde et une reprise explicite si le document ne finit pas de charger ou si le shell web ne répond pas à sa requête de cycle de vie. Les statuts portent une sévérité explicite (information, succès, avertissement, erreur) attribuée par l’opération, sans analyse heuristique du message. L’événement WebView2 de fin de chargement ne prouve pas à lui seul que React est prêt. La reprise avertit que les données persistées et le profil Tools sont conservés, mais que l’état uniquement en mémoire peut être perdu. Le mode Tools possède une barre supérieure dédiée et masque le rail ainsi que le catalogue de navigation natif; la barre d’onglets reste visible et indique l’onglet Outils web actif. La WebView occupe la zone de travail sous cette barre. La fiche d’attente guide l’ouverture de `/tools`; les détails de diagnostic sont repliés. Le journal de démarrage est consulté dans le panneau inférieur. La revue visuelle (focus, DPI, raccourcis, messages d’erreur et fenêtre WebView2 sur la machine cible) reste une porte ouverte; voir H01–H03 et H16.

**Navigation par onglets — demande du 6 octobre 2026 :** les destinations du rail ouvrent un onglet et sélectionnent immédiatement la destination; les modules et ressources du menu latéral remplacent le contenu de l’onglet actif. Une icône « ouvrir dans un nouvel onglet » précède chaque module et ressource. La barre conserve un état actif très contrasté et défile horizontalement si les onglets dépassent sa largeur. `/tools` demeure un onglet WebView unique par surface active; quitter ou fermer cet onglet attend le reçu de cycle de vie existant. Le clic sur une destination déjà ouverte crée un nouvel onglet depuis le rail; les actions internes qui réutilisent une destination déjà ouverte peuvent la sélectionner.

Une sélection dans Tools appartient à Tools; elle ne devient pas le projet natif actif par simple navigation. Au premier jalon, les deux interfaces affichent leur contexte propre. Un contexte identique peut être transmis lorsque la correspondance exacte a été vérifiée; un écart donne un diagnostic sans sélectionner un projet similaire.

L’écran natif masque la vue Tools sans arrêter ses services; le retour conserve l’instance WebView lorsqu’elle n’a pas été remplacée. Une destruction nécessaire passe par la confirmation de sauvegarde du shell web. L’effet sur les champs DOM non enregistrés et sur `sessionStorage` doit encore être exercé dans la fenêtre intégrée.

**Garde livrée dans la source :** toute sortie de Tools demande au shell web un reçu applicatif fixe. Seul `saved` avec zéro sauvegarde en attente autorise le changement; état `cached`, `failed`, conflit, erreur, délai dépassé, état local non hydraté ou échec de lecture/écriture bloque la transition et garde Tools au premier plan. La fin de chargement du document bloque aussi la bascule et la fermeture tant que le shell n’a pas répondu; depuis Tools, l’utilisateur peut explicitement recréer cette vue après un avertissement sur l’état en mémoire, que le document soit bloqué ou qu’une requête de cycle de vie ait expiré. La vue Sites est créée avec son profil propre. Les contrôles automatisés du protocole ne remplacent pas la confirmation en fenêtre, qui reste à valider.

### 4.3 Contrat de bascule entre les deux modes

Le contrôle est toujours visible dans le shell desktop et propose **Atelier natif** et **Outils web**. Il commande un changement d’écran dans la même fenêtre, pas le lancement d’une seconde application. Le dernier écran natif est conservé en mémoire pendant la session courante; au redémarrage, le démarrage suit le comportement natif par défaut. La maquette de ces deux états est illustrative; elle ne prouve pas que le rendu Windows est déjà qualifié.

| Action | Comportement attendu |
|---|---|
| **Atelier natif** | Revenir au dernier écran natif consulté et à son contexte de session. Le changement depuis Tools attend un reçu `saved` avec zéro écriture en attente; en cas d’état incertain, garder Tools visible et expliquer pourquoi la bascule est retenue. |
| **Outils web** | Afficher la WebView `/tools` intégrée et retrouver la page et le profil Tools conservés dans cette session. Le projet natif actif ne change pas par ce seul clic. |
| **Sites et médias** | Reste une destination distincte avec son profil et sa politique existants. Elle n’est pas ajoutée comme troisième mode à ce sélecteur; le contrôle indique un état neutre tant que Sites est au premier plan. Quitter Tools pour Sites garde la même barrière de sauvegarde. |

Les deux modes gardent leurs données métier dans leurs autorités respectives. L’identité de projet suit le registre canonique `project/` et se projette dans D1/web et SQLite/Desktop par le coordinateur de synchronisation décrit dans [le plan du registre projet commun](project-registry-sync-plan.md). La continuité relit `projectId`, propriétaire, titre et `draftId`; un projet absent ou différent produit un état explicite, sans rapprochement approximatif ni écriture directe dans une base. La parité d’identité doit être vérifiée au démarrage, avant sélection, après mutation et lors des allers-retours de mode.

Le choix de mode ne doit pas réinitialiser les champs web non sauvegardés, perdre la page, changer l’onglet natif actif, ni laisser une réponse tardive agir sur un autre projet. La WebView est masquée/conservée selon le cycle existant; sa destruction ou son remplacement suit le protocole de sauvegarde déjà présent.

### 4.4 Terminal intégré transversal

Le shell desktop fournit un panneau Terminal depuis l’atelier natif, Sites et `/tools`. Le menu Affichage ouvre l’onglet Terminal et la commande `Ctrl+J` permet d’afficher ou de masquer le panneau. Celui-ci se redimensionne en bas ou à droite; le bouton Masquer le ferme sans interrompre la session. En mode `/tools`, la WebView conserve sa page et sa session pendant que son rectangle central s’adapte au panneau.

À la demande du 6 octobre 2026, la coque possède aussi un panneau utilitaire inférieur indépendant avec les onglets **Terminal**, **Journal**, **Ports** et **Sortie**. Son Terminal a son propre `terminal::Workspace`, ses propres onglets et PTY; il peut rester ouvert simultanément au terminal transversal du panneau droit. **Panneau bas** contrôle sa visibilité sans déplacer ni arrêter le terminal existant. Dans `/tools`, **Démarrer ou vérifier /tools** et **Téléchargements** sont placés dans la barre supérieure près du bouton Terminal; le bouton Journal n’est plus dans le bandeau de page.

Le panneau lance à la demande un shell persistant dans le dossier du dépôt détecté; `TRACK_CONTENT_WORKSPACE` peut imposer un dossier. Le backend `portable-pty` fournit un véritable terminal ConPTY sous Windows (PTY sous Unix), et `vt100` conserve la grille, les couleurs ANSI, l’historique et le curseur. Les touches, les raccourcis de contrôle et le collage sont transmis pendant la saisie; la taille du PTY suit le panneau. Les réponses usuelles aux requêtes de statut et de capacités VT sont renvoyées au processus. Cela permet les outils interactifs et les interfaces plein écran courantes qui utilisent le protocole VT standard. Après une sortie ou un arrêt, le shell reste arrêté jusqu’à une action explicite « Démarrer » ou une nouvelle ouverture du panneau. Arrêter termine PowerShell et son arbre de processus Windows. Aucune entrée shell n’est exposée au protocole agent ni à la WebView. Les extensions de protocole modernes, les événements souris du terminal et la sélection/copie de cellules ne sont pas encore intégrés; la compatibilité doit être éprouvée avec les commandes réellement utilisées.

`cargo check` passe pour cette tranche. La qualification visuelle reste à faire dans la fenêtre Windows : ouverture dans les trois destinations, positionnement bas/droite, redimensionnement, conservation d’une session masquée, saisie/sortie d’une commande et fermeture de l’application.

## 5. Lancement et développement dans le dossier unique

### 5.1 Emplacements

| Objet | Emplacement / règle |
|---|---|
| Sources et commandes | `C:\Users\kevin\Allproject\track_content` uniquement |
| Sources Rust | `native/track-content-desktop/` dans ce dépôt |
| Cache et binaire Cargo | `native/track-content-desktop/target/`; ne pas construire un second checkout |
| Dépendances web | `node_modules` et store pnpm existants; pnpm 10.25.0 canonique |
| Runtimes spécialisés | Réutiliser `native/track-content-desktop/runtime/` présent; ne pas recopier les moteurs par lancement |
| D1 local | État local Wrangler existant, résolu par la configuration; pas de reset, déplacement ou remplacement silencieux |
| SQLite Desktop | `%USERPROFILE%\.track-content\TrackContent\Desktop\track-content.db` dans le worktree principal; profil isolé pour chaque worktree secondaire |
| Profils WebView | Profils persistants `sites-profile` et `tools-profile` sous le stockage Desktop propre au worktree, distincts |
| Logs et fixtures | `work/desktop-hybrid-validation/<run-id>/`; données synthétiques et rapports uniquement, pas une copie des sources |
| Médias et projets | Emplacements actuels; toute modification métier garde son service canonique |

Les caches de compilation, profils et fixtures sont des sorties ou données. Ils ne deviennent pas un second espace de développement. Les snapshots de sources du packager historique ne servent pas à valider les lots de ce plan. Les sauvegardes métier imposées par les services CapCut restent nécessaires à leurs transactions.

### 5.2 Compilation et runtimes

La compilation du mode développement doit utiliser le scheduler partagé, un budget déclaré et le verrou Cargo existant. Réutiliser son cache; ne pas compiler ni empaqueter automatiquement à chaque lancement. Après une modification Rust, exécuter les contrôles ciblés puis reconstruire le binaire. Les modifications web utilisent le rechargement de Vinext, avec signalement des erreurs.

Le résolveur doit distinguer le mode développement dans le dépôt et le mode installé. Le mode dépôt détermine les runtimes par des chemins vérifiés vers `native/track-content-desktop/runtime`; le mode installé conserve son layout `runtime`. Le debug peut garder son repli PATH documenté; le mode Release ne reçoit pas un repli implicite. Tester worker, script bridge, Sites et reprise des watchers, qui doivent résoudre le même environnement.

La source contient parfois des changements non commités. Une identité de build doit enregistrer le commit **et** une empreinte des fichiers concernés, pas seulement une version Cargo `0.1.0`. Les contrôles et la compilation s’exécutent dans le dossier courant pendant un créneau sans modification des fichiers concernés; le verrou de ressources n’est pas présenté comme un verrou contre l’édition. Si l’empreinte change, le résultat est à revérifier.

**Cycle actuellement disponible dans les sources :** lancer la fenêtre depuis le dépôt (`cargo run --locked --bin track-content-desktop` après contrôle Cargo sous le scheduler partagé), choisir « Outils web », puis demander au helper d’attacher ou démarrer `/tools`. Il n’existe pas encore de lanceur unique précompilé qui recompile automatiquement toutes les sources. `tools/dev-local.mjs --desktop-managed` refuse les ports app non reconnus, vérifie une session compatible et ne ferme que les processus enfants qu’il a créés. Le cycle complet depuis une fenêtre Windows n’a pas encore été observé.

### 5.3 Services et identité d’instance

Le cycle retenu est : `checking → attached | starting → ready | degraded | blocked → stopping → stopped`. Les transitions sont publiées avec leur cause. L’absence de Speech ou du renderer ne doit pas empêcher la fenêtre native, l’affichage des documents ou la lecture des diagnostics; seul le parcours qui en dépend est bloqué.

1. Canonicaliser le dépôt et la configuration de ports; vérifier WebView2 et les exécutables sans téléchargement.
2. Lire les locks existants et vérifier l’identité de chaque instance, son protocole, son PID vivant, ses chemins de données et ses capacités.
3. Attacher une instance compatible. Une réponse HTTP 200 ou un port ouvert ne suffit pas.
4. En cas de port étranger ou instance incompatible avec travail actif, bloquer le démarrage de ce service et expliquer le conflit. Ne tuer aucun processus pour libérer un port.
5. Démarrer les services absents dans le dépôt avec des arguments fixes. Réutiliser les services disponibles; démarrer les capacités lourdes à la demande après un premier flux fiable.
6. Attendre des contrôles bornés et afficher les logs pertinents. Ouvrir la page seulement après disponibilité du serveur web, de sa session locale et de la persistance nécessaire au parcours.

**Contrat livré, volontairement minimal :** `GET /api/desktop/session` renvoie un JSON versionné avec `service_id`, `instance_id`, `protocol_version`, `environment`, `tools_path`, `owner_key` et preuve de binding D1 local. Il répond uniquement en développement sur `localhost` ou `127.0.0.1` au `TRACK_APP_PORT` configuré dans le `.env` racine du worktree; le client Rust vérifie aussi l’UUID, le propriétaire non vide et la persistance attendue. Il n’atteste ni les capacités vidéo/Speech, ni l’identité du processus, ni l’empreinte complète des sources : ces preuves restent à ajouter seulement si un lot ultérieur en a besoin.

La route de session et son utilisation Rust disposent de tests de contrat. `/api/tools/health` reste l’autorité des capacités vidéo/Speech; le mode desktop-managed permet leur absence sans empêcher l’ouverture de l’interface web. L’attachement séparé de chaque service métier, son état réel et l’identité des processus ne sont pas encore qualifiés.

En mode `--desktop-managed`, le superviseur lance ou attache le serveur web avant les sondes des services facultatifs. Les gestionnaires d’arrêt sont installés avant cette initialisation; un arrêt annule les sondes et interdit tout lancement d’enfant après leur retour. Le mode terminal conserve l’attente de disponibilité des services avant le lancement web. La mesure et les contrôles du changement sont consignés dans [le compte rendu du 24 octobre](../../../memory/2026-10-24/web-tools-startup-optional-services.md).

Chaque processus est `owned` ou `attached`. La fermeture n’arrête que les processus possédés par la session, après sauvegarde et traitement des jobs actifs. Un service attaché reste disponible. Pour un job en cours, l’utilisateur peut garder l’application ouverte ou demander une annulation coopérative; ne pas abandonner une écriture CapCut à moitié. L’arrêt forcé après un délai borné exige une vérification du job et une reprise explicite, sans effacer les reçus.

### 5.4 Ports, origine et session locale

Les ports de chaque worktree sont fixés dans son `.env` racine : `TRACK_APP_PORT`, `TRACK_VIDEO_PORT`, `TRACK_SPEECH_PORT`, `PROJECT_DOSSIER_PORT` et `TRACK_HYPERFRAMES_PORT_OFFSET`. Le worktree principal conserve 3100, 8788, 8789, 8790 et l’offset HyperFrames 0. Les offsets HyperFrames réservés sont 0, 10000, 20000, 30000 et 40000; chaque plage couvre les `folder_id` de 0 à 9999 sans chevaucher celle d’un autre worktree. Chaque worktree secondaire doit fournir des valeurs distinctes; le superviseur refuse un profil incomplet ou un port occupé par un service d’un autre worktree. Aucun port suivant n’est choisi automatiquement.

L’origine `/tools` est `http://127.0.0.1:<TRACK_APP_PORT>` et le profil Desktop est isolé par worktree, afin que IndexedDB, localStorage, la session et les fichiers locaux ne soient pas partagés par erreur. `TRACK_HYPERFRAMES_PORT_OFFSET` s’ajoute au port projet `13002 + folder_id`. Un profil lié à `localhost` n’est pas celui de `127.0.0.1`, même sur la même machine.

Le serveur web du mode quotidien reste en développement avec l’authentification locale existante, lié au loopback. Vérifier également le binding D1 local, le propriétaire renvoyé par les API et la réponse de persistance; l’identité `local-dev-user` ne donne pas accès par elle-même aux projets d’un autre propriétaire. Un inventaire vide ne prouve pas l’absence historique des projets.

Le passage à `vinext start`/mode production n’est pas qualifié dans ce plan initial. Il exige un contrat de session Desktop séparé, des tests et un lot explicite; ne pas élargir simplement le bypass de développement. Les reçus d’approbation native et les gardes d’écriture métier restent distincts de la connexion web.

## 6. WebView Tools : navigation, exports et changement de surface

### 6.1 Navigation ouverte et accès CDP permanent

Outils web et Sites acceptent toute URL HTTP/HTTPS sans identifiant intégré. Outils web garde CDP; Sites expose un port dynamique seulement après le passage explicite au mode médias, et `browser cdp` renvoie les endpoints actifs correspondants. Les agents pilotent les pages par le protocole lorsque cet endpoint est disponible, sans allowlist ou approbation supplémentaire.

Les profils Tools et Sites restent séparés; aucune connexion Chrome externe n’est importée. Le mode connexion manuelle de Sites ne publie pas CDP; les limitations et la qualification du Chrome runtime CEF figurent dans le guide Sites.

Sites et Outils web acceptent tout domaine HTTP/HTTPS. Les favoris peuvent être ajoutés, renommés, réordonnés et supprimés sans devenir une liste de domaines autorisés. Les commandes API `sites` restent un parcours métier séparé; CDP fournit le contrôle direct uniquement sur les surfaces et modes où l’endpoint est ouvert.

### 6.2 Export et copie

Tools doit conserver les actions existantes : presse-papiers, téléchargement de texte, JSON, Markdown, SRT, VTT, images, audio, vidéos et exports archive déjà proposés. Recenser les types réels avant de fixer l’allowlist. Vérifier téléchargements HTTP et `blob:`, clic utilisateur, nom assaini, extension/type cohérents, annulation et échec disque.

Chaque téléchargement Tools possède un nom visible et une destination choisie ou un dossier Tools clairement affiché dans le logiciel. Aucun téléchargement n’écrase une destination existante silencieusement. Un fichier arbitraire n’est pas automatiquement inscrit comme artefact natif : l’enregistrement natif exige identité projet, chemin vérifié et SHA-256 selon les services actuels.

Le plan et la mémoire utiles doivent être consultables depuis les surfaces existantes de documentation/dossiers. L’intégration future vérifie leur lecture, copie et téléchargement dans le logiciel; le seul lien local dans une conversation ne constitue pas la validation de cette exigence produit.

### 6.3 Pont applicatif minimal livré

Le pont est un événement applicatif fixe `track-content:desktop-lifecycle` et un message IPC versionné (`close`, `reload`, `surface-change`). Le contrôle React vide les documents par les thunks Redux, lit l’instantané de persistance via un thunk Redux, refuse les opérations actives et n’envoie `saved` que lorsque les deux stores sont en phase `synced` avec zéro pending/conflit. `cached`, `failed`, erreur cache, conflit, indisponibilité D1 et expiration gardent la page accessible; le délai côté React est inférieur au délai d’attente natif. Le natif vérifie l’UUID de session courante, l’identifiant de requête et `pending_count == 0` avant de fermer, recharger ou remplacer la WebView.

Le premier affichage reçoit son contexte via l’URL vérifiée. Les messages internes versionnés sont liés à une instance UUID courante et à une origine Tools exacte. Le pont ne commande ni rendu, ni écriture CapCut, ni shell.

Le message de cycle de vie est un objet fermé contenant la version de protocole, l’UUID de session, l’identifiant de requête et l’action autorisée. Le shell web vérifie l’absence de tâche active, vide les écritures documentaires par les thunks et vérifie les états de sauvegarde D1/cache avant de répondre. Le natif ignore une session périmée et n’accepte que `saved` avec zéro élément en attente. Ce reçu protège la transition; il ne prétend pas prouver la persistance de toutes les opérations métier non couvertes par ces stores.

CDP permet aux agents de lancer des scripts dans la page WebView. Le pont natif de cycle de vie reste un protocole applicatif fixe, auditable, lié à la session, sans script fourni en entrée.

## 7. Identité, persistance et concurrence métier

### 7.1 Matrice d’autorité

| Donnée | Autorité actuelle à conserver | Règle hybride |
|---|---|---|
| Projet/édition web | D1 et stores web existants | Redux demeure façade client; préserver conflits, retries et caches |
| Brouillon web non sauvegardé | Profil Tools / IndexedDB et stores web | Ne pas le présenter comme sauvegarde serveur; ne pas purger au redémarrage |
| Navigation web | URL, puis `sessionStorage` du document | Le contexte explicite prime; une destruction de vue peut perdre la session temporaire |
| Projet/révision natifs | SQLite Desktop | Aucun PATCH web ne met à jour SQLite par effet de bord |
| Liaison CapCut | Registres et contrôles exacts du parcours concerné | Valider `projectId`, titre et `draftId`; bloquer une divergence entre autorités |
| Dossier de production | Gestionnaire canonique et `project/Index.md` | Pas de nouveau dossier ni de nouvelle paire pour rendre Tools visible |
| Résultat/rendu | Reçu et registre du service qui l’a produit | Une vue web ne vaut pas reçu natif; transfert éventuel explicite et hashé |
| Mémoire | `memory/index.md` et comptes rendus datés | Préserver l’accès par interface, copie et téléchargement |

### 7.2 Transmission du projet

Reprendre les noms exacts déjà traités dans `studio-session.ts`. Exemple de forme d’URL, avec **valeurs fictives** :

```text
http://127.0.0.1:3100/tools?projectId=ID_EXPLICITE&tool=reuse&capcutDraftId=DRAFT_VERIFIE
```

Construire la query par encodage URL, valider `tool` dans le catalogue et ne jamais y mettre jeton ou chemin sensible. Pour le tableau d’accueil, omettre `tool` suivant le contrat de `toolsSearch(..., true)`.

Avant de transmettre un contexte natif : lire le projet web du bon propriétaire, comparer l’identifiant et le titre exact, vérifier la liaison unique et le brouillon CapCut réel. Les numéros de révision D1 et SQLite ne sont pas comparables entre eux; comparer l’identité et le contenu pertinent avec sa provenance. Si le projet manque côté web, ouvrir l’accueil Tools pour une sélection explicite ou afficher l’écart; ne créer ni importer ni lier automatiquement.

Le projet sélectionné dans Tools peut ensuite changer par l’utilisateur. Cela n’active pas silencieusement un autre projet natif. Toute action native continue de demander son ID exact et sa révision attendue. Revalider la correspondance lors d’un retour si une action liée doit être proposée.

### 7.3 Import et synchronisation

Aucun import D1/browser/dossiers n’est requis pour ouvrir Tools. Les imports existants restent des opérations à aperçu/confirmation et reçus, sans écriture directe dans leurs sources. Un import navigateur vers SQLite Desktop ne remplit pas le profil WebView2. Les brouillons d’un ancien navigateur ne sont donc pas supposés présents.

Si une ancienne donnée locale doit être reprise dans Tools, vérifier d’abord source, propriétaire, origine et existence d’un chemin d’import adapté. L’export navigateur existant n’autorise pas une restauration improvisée dans les fichiers du profil. Préserver la source et documenter le blocage si aucun contrat n’existe. La fusion bidirectionnelle des bases est reportée à un lot séparé, seulement si un usage la justifie.

### 7.4 Protection des écritures

Ne bloquer aucun écran par sa seule ouverture. Les lectures et consultations peuvent cohabiter. Les écritures sur un même `draftId` passent par le même scheduler utilisateur et un verrou commun, avec CapCut fermé et les sauvegardes transactionnelles existantes. L2/L4 vérifient le contrat exact des locks utilisés par web et natif; si deux services utilisent des locks différents pour le même brouillon, corriger cette incompatibilité avant l’essai d’écriture hybride.

Une édition de document protège sa révision attendue dans son autorité. Avant une action native issue d’un contexte web ou inversement, relire l’identité et l’état source; aucune approbation n’est transmise implicitement d’un environnement à l’autre. Les scripts masqués par Desktop pour absence de liaison vérifiée ne deviennent pas autorisés parce que leur bouton existe dans Tools. L’exécution web garde ses propres gardes; tout écart de préservation confirmé bloque le parcours d’écriture concerné jusqu’à correction.

Les services natifs et web gardent leurs historiques séparés au premier jalon, avec une provenance visible. Une collecte de rapports en lecture seule est envisageable ensuite; elle ne duplique pas des opérations et ne fabrique pas de succès.

## 8. Lots de réalisation et portes de validation

Les lots sont exécutés dans cet ordre pour les dépendances. Aucun agent parallèle n’est lancé implicitement par ce plan. Les validations lourdes prennent le scheduler; aucune source n’est copiée pour isoler un lot.

| Lot | Priorité | Dépendances | Livrable |
|---|---|---|---|
| L0 | P0 | Aucune | Baseline, parcours retenu et preuves d’identité |
| L1 | P0 | L0 | Hôte WebView commun et écran Tools |
| L2 | P0 | L0, intégration L1 | Lanceur quotidien, runtimes et cycle des services |
| L3 | P0 | L1, L2 | Session Tools, persistance, documents et exports |
| L4 | P0 | L2, L3 | Contexte projet et écritures CapCut cohérentes |
| L5 | P0 | L1 à L4 | Flux utilisateur Reuse, reprise et qualification quotidienne |
| L6 | P1 | L5 | Améliorations natives guidées par les usages |
| L7 | Différé | Besoin de distribution explicite | Distribution sans staging de sources utilisées comme workspace |

### L0 — Relevé reproductible

- Consigner l’état Git, empreintes des fichiers d’entrée, binaire choisi, version des runtimes et WebView2, ports, locks, services et baux actifs.
- Vérifier le `help` du binaire choisi puis son bootstrap réel. Si le binaire installé précède `agent context`, choisir une compilation contrôlée du dépôt; ne pas annoncer les commandes de la source comme disponibles dans l’installation.
- Lire les projets avec les API/CLI en lecture seule, identifier le propriétaire web, le chemin D1 utilisé et le projet natif éventuellement correspondant.
- Choisir le dossier web à consulter et la fixture Reuse; aucune création métier ad hoc.
- Relever état source/CapCut avant le test et préserver les SHA-256/IDs pertinents.

**Acceptation :** baseline copiable, sources identifiées, aucun port/service/projet supposé, distinction claire des inconnues. Les données réelles ne sont pas modifiées par ce lot.

### L1 — WebView et navigation

- Extraire l’hôte commun et garder la politique Sites inchangée.
- Sélecteur toujours visible **Atelier natif / Outils web** livré dans le shell, directement accessible depuis les écrans principaux et indépendant du lien latéral.
- Conserver le dernier écran natif en état de session et la vue Tools au fil des bascules; ne pas introduire de préférence persistée au redémarrage dans ce lot.
- Vérifier focus, raccourcis, DPI, redimensionnement, couche au-dessus des panneaux egui et visibilité au changement d’écran.
- Appliquer les politiques séparées, profils persistants, gestion des erreurs runtime/page et fenêtres nouvelles.
- Prévoir les événements internes de sauvegarde nécessaires au changement Atelier natif/Tools/Sites, sans pont de mutation.

**Acceptation :** une seule vue active; le sélecteur reste visible et le mode change par une action; dans la session, le retour retrouve l’écran natif et la page Tools précédents; Tools reste affiché tant que l’accusé fiable n’est pas reçu; Sites ne gagne aucun hôte autorisé; Tools refuse navigation externe et `/studio`; aucun état de navigation n’est prétendu restauré après redémarrage.

### L2 — Mode dépôt et services

- Ajouter le résolveur commun développement/installation et tester tous ses consommateurs, y compris watchers.
- Définir l’adaptateur de session fermé et sa déclaration de ressources; récupérer le lancement actuel sans arrêt automatique d’un serveur app attaché.
- Ajouter l’identité de session, attachement compatible, timeout, processus possédés et logs bornés; garder les sous-services indisponibles en mode dégradé.
- Vérifier les bindings loopback et CORS réels; ne pas affirmer que `vinext dev --port` force un bind local sans preuve.
- Fournir le point d’entrée quotidien et sa documentation, puis vérifier qu’aucun staging de sources, ZIP ou réinstallation n’est créé.

**Acceptation :** deux ouvertures ne doublent pas les services; un port occupé étranger n’est pas tué; un service attaché survit à la fermeture; jobs/descendants possédés sont suivis; le Release du dépôt retrouve les runtimes sans copie.

### L3 — Session, persistance et sorties

- Vérifier `local-dev-user`, binding D1, `ownerKey`, l’inventaire du propriétaire et les réponses d’erreur; exposer un propriétaire différent comme un écart.
- Exercer la priorité URL/session, cache indisponible, sauvegarde différée et reprise réseau; garder les endpoints RTK Query et stores existants.
- Vérifier la reprise du contexte Tools après plusieurs bascules et le redémarrage autorisé; garder les sélections Tools distinctes de `project_id` natif.
- Vérifier copier et télécharger plan, prompts, mémoire, JSON/SRT/VTT et un export archive déjà proposé, ainsi qu’un résultat média disponible.
- Implémenter la politique Tools des téléchargements et la protection des brouillons lors de la destruction/rechargement.

**Acceptation :** données serveur relues après redémarrage, brouillon local non perdu sur l’interruption couverte, absence de faux succès durable, copies/exports récupérables depuis l’application. Si Redux est migré, couvrir les familles de tests définies dans [`memory/agents/06-application-web.md`](../../../memory/agents/06-application-web.md).

### L4 — Identité et écritures

- Implémenter le rapprochement en lecture seule et son diagnostic; couvrir projet absent, propriétaire différent, archivé, titre différent, liaison déjà prise et mauvais `draftId`.
- Transmettre des identifiants entre les écrans uniquement après relecture des deux autorités; afficher les écarts sans créer de liaison ni synchroniser les enregistrements.
- Vérifier le même scheduler, les clés de verrou CapCut et les préconditions web/native; aucune garde ne doit être contournée pour réussir le flux.
- Contrôler les révisions et messages tardifs après changement de projet; distinguer exécutions web et natives.

**Acceptation :** un mauvais ID/titre refuse l’action avant écriture; deux demandes concurrentes sur le même brouillon ne s’exécutent pas ensemble; ouvrir une autre interface ne bloque pas les lectures; aucun projet ou liaison n’est créé par navigation.

### L5 — Premier parcours quotidien

- Dans la fenêtre native, ouvrir Tools et le dossier retenu; copier un prompt et télécharger un document.
- Alterner plusieurs fois entre Atelier natif et Tools; confirmer que l’écran natif, l’onglet, la route web, les champs sauvegardés et les deux sélections de projet restent cohérents.
- Lancer le précontrôle Reuse puis la conversion si elle est nécessaire; inspecter le rapport et le statut réel d’enregistrement d’artefact.
- Vérifier piste standard ajoutée, sources masquées/conservées, autres pistes intactes et absence de marqueurs Pro dans les textes ajoutés.
- Rejouer le précontrôle : il doit reconnaître la réparation déjà appliquée sans nouvelle piste.
- Revenir au natif, rouvrir Tools, puis redémarrer la session et vérifier contexte, documents et résultats.
- Exercer une panne de service, un port étranger, une sauvegarde indisponible et une fermeture avec job actif dans des fixtures de données, sans copier les sources.

**Acceptation :** parcours de bout en bout observé, résultat vérifié et récupérable, idempotence, reprise documentée, mesures attribuées à leur intervalle. Aucune conversion du brouillon utilisateur n’est automatique au lancement de Desktop.

### L6 — Progression native après qualification

Prioriser une action native par fréquence d’usage, blocage réel, effort vérifié et valeur utilisateur. Conserver le moteur partagé quand il fonctionne. Pour chaque action, livrer le précontrôle, l’exécution, l’annulation, le résultat accessible, la reprise et les preuves. Une amélioration d’écran seule ne change pas son statut de parité.

**Acceptation :** mise à jour de la matrice avec preuve source/CLI/GUI/flux; Tools reste disponible et aucune obligation de porter les 18 outils en une fois n’est réintroduite.

### L7 — Distribution ultérieure

Conserver les scripts/archives historiques. Leur procédure actuelle copie des sources pour compiler; elle n’est pas un chemin de validation quotidien conforme au dossier unique. Si une distribution est demandée, construire depuis les sources courantes contrôlées, préparer un dossier de sortie contenant les artefacts nécessaires, sans transformer la sortie en second workspace source.

Le contenu web et sa session production locale demandent une étude distincte. Une archive contenant seulement `app/domain` ne livre pas `/tools`. Un ZIP ou installateur futur reste un transport de version, pas une exigence du cycle de développement.

**Acceptation :** uniquement à ce stade : contrat de build unique, runtime web livré/testé, reprise des données, puis smoke de distribution autorisé et adapté; les exemples historiques de staging ne servent pas de raccourci.

## 9. Matrice de contrôles

| ID | Scénario | Preuve attendue | Porte |
|---|---|---|---|
| H01 | WebView2 absent | Diagnostic, aucune installation automatique, natif disponible | L1 |
| H02 | Bascule Atelier natif/Tools, Sites et focus/DPI | Inspection dans la fenêtre, sélecteur toujours visible, retour au dernier écran/page durant la session, une vue active et profils corrects | L1 |
| H03 | Navigation externe, `/studio`, popup | Refus observable, aucun navigateur externe ouvert | L1 |
| H04 | Deux démarrages et port tiers | Attachement unique ou blocage précis; PID tiers intact | L2 |
| H05 | Runtime Release depuis le dépôt | Tous les chemins résolus sans copie ni PATH implicite | L2 |
| H06 | Service métier manquant | Shell et documents disponibles, action dépendante bloquée | L2/L3 |
| H07 | Propriétaire D1 ou projet absent | Écart affiché, aucun autre projet choisi/créé | L3/L4 |
| H08 | URL explicite et session précédente | Bonne sélection ou erreur explicite, pas de remplacement silencieux | L3 |
| H09 | Sauvegarde différée, D1/cache indisponible | État fidèle, brouillon préservé, reprise cohérente | L3 |
| H10 | Downloads HTTP/blob, copie, ZIP, Markdown | Fichiers récupérables, annulation propre, aucun écrasement | L3 |
| H11 | Mauvais titre/draftId/révision et réponse tardive | Refus avant écriture ou réponse écartée | L4 |
| H12 | Deux writes CapCut web/native | Verrou commun et reçus attribués au bon projet | L4 |
| H13 | Reuse sur fixture puis parcours utilisateur | Conservation et idempotence vérifiées; rapport accessible | L5 |
| H14 | Masquage, changement Sites, fermeture et relance | Sauvegardes contrôlées, services attachés préservés, données relues | L5 |
| H15 | Mesure du flux | Horodatages, fenêtre d’observation CPU/RAM et limites | L5 |
| H16 | Bascule répétée et continuité de contexte | Plusieurs allers-retours, sauvegarde différée ou en conflit, page/écran natif restaurés en session, sélections natives/web non confondues; après redémarrage, données sauvegardées relues sans promesse de restaurer le mode ou l’écran | L1/L3/L5 |

Les tests unitaires/contrats vérifient URL, politiques, identité, états, révisions et cycle de possession. Les tests HTTP/CLI valident les réponses et gardes. Le contrôle visuel reste une inspection humaine dans la WebView autorisée ou un dispositif natif spécifiquement adapté; aucune automatisation de navigateur externe n’est utilisée. Un screenshot egui ne prouve pas les pixels WebView ou le succès d’une écriture.

## 10. Mesures et maintenance quotidienne

Pour chaque run qualifié, enregistrer : empreinte source et binaire, versions, projet/brouillon exacts, baux, temps du modèle éventuel, `startedAt`/`completedAt` de l’opération, première fenêtre visible, première page utilisable, premier aperçu métier, résultat final, erreurs, reprise et cache réellement réutilisé. La réserve système de 8192 Mio et le plafond CPU par défaut restent des gardes d’admission.

Mesurer CPU et mémoire dans une fenêtre explicitée avec descendants; le helper de packaging déjà présent peut servir à observer un processus sans lancer un assemblage. Ne pas déduire un pic depuis un budget scheduler. Sans horodatage initial, la durée totale est inconnue. Aucune performance Tauri/Rust/WebView n’est comparée sans protocole comparable.

La routine de travail est : constater l’état, choisir un lot, modifier dans le dépôt, contrôler les fichiers concernés, construire si nécessaire, vérifier le parcours concerné, consigner résultat/limites et poursuivre. Il n’y a ni obligation de lancer un agent tous les jours ni automation récurrente créée par ce document.

Le retour après erreur conserve sources, logs et données. Si le nouveau binaire ne démarre pas, reprendre la dernière révision source fonctionnelle par une opération Git non destructive ou corriger dans le dépôt; ne pas réinitialiser les modifications utilisateur. Une ancienne version binaire ne doit ouvrir la base qu’après vérification de compatibilité du schéma. Aucun rollback de données n’est déduit d’un rollback du code.

## 11. Documentation à maintenir avec la réalisation

| Document | Rôle |
|---|---|
| Ce plan | Décisions, dépendances, lots et acceptation |
| [`02-budget-automatisation.md`](../../../memory/agents/02-budget-automatisation.md) / [`07-logiciel-de-bureau.md`](../../../memory/agents/07-logiciel-de-bureau.md) | Dossier unique, exceptions WebView, mode quotidien, contrats agents |
| [README Desktop](../README.md) | Entrée lisible, statut réel et lancement disponible |
| [Référence UI/UX](interface-ui-ux-reference.md) | Destinations et états; séparer cible et captures observées |
| [Guide agent-first](agent-first-cli.md) et [index](agent-first/INDEX.md) | Binaire/commandes réellement disponibles et accès au plan |
| [Guide Sites](sites-integration.md) | Politique fournisseur conservée et refactorisation vérifiée |
| [Matrice de parité](tool-parity.md) | Parité native distincte de l’usage web intégré |
| [Guide packaging](../packaging/README.md) | Historique de distribution; mode quotidien prioritaire |
| [Rapport `desktop-hybrid-validation.md`](desktop-hybrid-validation.md) | Preuves de H01–H16 réellement exécutées et limites connues |
| [Index mémoire](../../../memory/index.md) | Décisions, incidents, résolution et limites par date |

Lors de chaque lot, garder le schéma, le catalogue, le guide et les statuts cohérents. Ne publier aucune commande comme disponible avant son implémentation. Les preuves historiques de paquet ne sont ni supprimées ni réattribuées au binaire courant.

## 12. État de suivi au 4 octobre 2026

- [x] Plan détaillé et décisions documentées.
- [x] Consignes racine alignées avec Tools intégré et le dossier unique.
- [x] Plan référencé dans les points d’entrée documentaires.
- [ ] L0 — Source/données/instances relevées pour un run quotidien réel; la baseline reproductible reste à consigner.
- [~] L1 — Hôte, sélecteur, retour après reçu de sauvegarde, onglets des destinations et séparation visuelle du mode Tools ajoutés. Le mode masque le rail et le catalogue natifs mais conserve la barre d’onglets au-dessus de la WebView. `cargo check` et `cargo build` réussissent; l’état de navigation n’est pas persisté au redémarrage. Le nouveau binaire n’a pas encore été lancé en fenêtre; focus, DPI et comportement du sélecteur restent à vérifier.
- [~] L2 — Route de session et helper d’attachement/démarrage adaptés; lancement depuis la fenêtre et services bout en bout non vérifiés.
- [~] L3 — Session locale, contrôle D1, téléchargements et flush documentaire raccordés; parcours de persistance dans la WebView non observé.
- [ ] L4 — Rapprochement/liaison de contexte métier web/native non ajouté; aucune association créée par navigation.
- [~] L5 — Tests de conversion Reuse sur contrats/fixtures synthétiques passés; parcours utilisateur avec un draft exact, rapport visible et reprise quotidienne non exécutés.
- [ ] L6 — Améliorations natives priorisées après L5.
- [ ] L7 — Distribution, seulement si demandée.

Le lot actuel livre la première tranche de code hybride et son rapport de preuve. `~` signifie partiellement implémenté ou automatiquement testé, sans satisfaire toute la porte d’acceptation. Aucun scénario visuel/quotidien n’est déclaré réussi sans observation dans la fenêtre. La parité native complète et la distribution restent reportées selon le périmètre retenu.
