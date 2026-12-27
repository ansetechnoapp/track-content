# Plan d’implémentation — panneaux gauche, droite et bas

Date : **4 octobre 2026**  
Statut : **panneau commun implémenté; captures natives et contrôles CEF réussis**
Périmètre : coque native Rust / eframe / egui de Track Content Desktop.

Les décisions d’interface ultérieures prévalent sur les mentions historiques de **Position** et de sélecteur à vue unique dans ce plan. Le comportement actuel — Accueil seul au premier affichage, ouverture explicite des vues et onglets multiples — est décrit dans la [référence UI/UX canonique](interface-ui-ux-reference.md#accueil-et-onglets-multiples-du-panneau--11-octobre-2026).

## Décision utilisateur du 11 octobre 2026 — fusion bas / droite

Cette décision remplace les dispositions décrites dans les décisions du 6 et du 7 octobre : un seul panneau commun possède les onglets **Terminal**, **Journal**, **Ports**, **Sortie**, puis les vues disponibles **Navigateur**, **Aperçu vidéo** et **Média**. Le menu **Position** déplace tout le panneau entre le bas et la droite, dans l’atelier natif comme dans **Outils web**. Le déplacement garde l’onglet actif, l’unique `terminal::Workspace`, les identités et l’état d’exécution des sessions, ainsi que les vues ouvertes.

Le panneau porte un état de visibilité, d’ancrage, d’agrandissement et de dimensions. **Panneau** et `Ctrl+J` masquent ou affichent le même hôte; **Terminal** ouvre cet hôte sur l’onglet Terminal sans créer PowerShell. Seuls **Démarrer** et **Nouveau terminal** démarrent un processus. Un panneau sans sessions laisse un onglet Terminal vide. La colonne **Sessions** est rendue lorsque l’espace horizontal le permet; les sessions deviennent des onglets lorsque le panneau est étroit.

Les préférences utilisent la version 3 sous la clé SQLite déjà en place. La migration v1/v2 conserve le dock Terminal, ses dimensions et sa visibilité; la visibilité d’un ancien panneau droit vide n’ouvre pas le panneau commun. La nouvelle disposition démarre en bas, masquée, avec une largeur mémorisée de 500 et une hauteur de 300 points. Les limites effectives protègent la zone centrale sans écraser les dimensions mémorisées. Changer d’ancrage ferme l’agrandissement et rétablit les dimensions normales; l’agrandissement reste disponible dans l’atelier natif.

Les maquettes et captures sont dans [Panneau commun repositionnable](../../../design/native-desktop-mockups/unified-work-panel-2026-10-11/README.md). Les contrôles CEF réussissent à droite et en bas, y compris les pixels Chromium, la lecture des dimensions enregistrées et 240 mouvements continus. Les limites du panneau Outils web sont définies par le rectangle central egui et passent à `WebView::set_bounds` après chaque rendu; les captures CEF ne constituent pas une mesure de pixels de la WebView2.

## Décision utilisateur du 6 octobre 2026 — panneau utilitaire inférieur

Cette décision historique est supersédée par la fusion du 11 octobre ci-dessus.

La demande illustrée ajoute un panneau inférieur à onglets **Terminal**, **Journal**, **Ports** et **Sortie**. Cette décision complète le plan initial et remplace sa contrainte d’un seul workspace Terminal : le Terminal déjà présent dans le panneau droit garde sa position et ses sessions; le panneau inférieur possède un second `terminal::Workspace` indépendant, avec ses propres onglets et processus PowerShell. Masquer le panneau inférieur conserve ses processus; seul **Démarrer** ou **+** dans ce nouveau terminal crée un shell.

### Adaptation VS Code du panneau inférieur — 6 octobre 2026

Les captures de référence montrent deux niveaux distincts : les destinations du panneau en haut, puis la session Terminal active avec une liste de terminaux séparée à droite. Track Content Desktop reprend cette structure sans reprendre les fonctions VS Code absentes de son contrat : **Terminal / Journal / Ports / Sortie** restent les onglets du panneau; le terminal sélectionné occupe la zone principale; la colonne **Sessions** à droite permet de sélectionner, créer et fermer une session et affiche son état. Le bouton **+** est l’action explicite qui ouvre un nouveau PowerShell. Aucun menu de profils, terminal partagé ou fractionnement n’est affiché tant que ces fonctions n’existent pas.

Le panneau reste ancré en bas et son bord supérieur redimensionnable constitue son contrôle de position. Son UI intérieure prend explicitement l’espace disponible (`take_available_space()`), et la hauteur choisie est persistée dans `utility_panel_height` entre 135 et 380 points (228 points par défaut). La barre d’onglets suit le thème Desktop et marque l’onglet actif par un soulignement bleu; l’émulateur terminal garde son canevas sombre. Les commandes Terminal et Téléchargements du mode `/tools` combinent pictogramme vectoriel, libellé et infobulle pour rester identifiables. La correction du thème doit tenir compte des fonds de panneau : un texte faible calculé pour le thème clair ne peut pas être posé sur un fond bleu nuit forcé.

Dans la barre supérieure Outils web, **Démarrer ou vérifier /tools** et **Téléchargements** remplacent leurs commandes actuelles dans le bandeau interne. Le bouton **Journal de la tâche** quitte ce bandeau; son journal reste consultable dans l’onglet inférieur **Journal**. **Panneau bas** contrôle la visibilité de la zone. Les vues **Ports** et **Sortie** lisent respectivement les ports locaux actifs et les sorties de l’exécution de script sélectionnée. À moins de 1180 points de largeur, la barre passe sur deux rangées pour garder les commandes près de Terminal sans chevaucher l’identité; les contrôles de navigation occupent la seconde rangée. Ces vues n’ajoutent aucune commande agent ni shell accessible à l’agent.

En mode `/tools`, le statut et les détails de session/téléchargement s’affichent sous les onglets du panneau inférieur, au-dessus de son contenu. Le bouton de repli de la barre supérieure Outils web masque ou réaffiche aussi ce bloc; quand il le réaffiche, il ouvre le panneau inférieur s’il est fermé. Les avertissements et erreurs restent signalés par son icône. Hors du mode `/tools`, le panneau inférieur ne montre pas ce diagnostic.

## Décision utilisateur du 7 octobre 2026 — agrandir le panneau actif

La vidéo de référence montre que le panneau de droite peut prendre toute la zone de travail située à droite de la navigation : le panneau central disparaît temporairement, mais son onglet reste ouvert. Un second clic rend la disposition côte à côte et le panneau droit conserve son onglet actif. Track Content Desktop reprend ce cycle avec une commande **Agrandir / Restaurer** placée dans la rangée d’onglets du panneau droit, après le bouton `+`, et reprise en texte dans **Affichage**.

La commande vit dans le panneau qu’elle agrandit : elle n’est dessinée que lorsque l’agrandissement est possible (panneau droit visible avec du contenu, hors mode `/tools`). Quand le panneau est masqué, seul le chemin **Affichage → Afficher le panneau droit** puis l’agrandissement reste disponible ; la barre supérieure ne conserve que la bascule de visibilité.

Ce mode est temporaire et distinct de la visibilité des panneaux. Il ne change pas la largeur enregistrée pour la disposition côte à côte et ne ferme pas les sessions. Le panneau inférieur et son contenu sont masqués pendant l’agrandissement, puis réapparaissent à la restauration. La navigation gauche reste visible lorsqu’il y a assez de place; à très faible largeur, son panneau textuel peut se replier temporairement tandis que le rail reste accessible. Le mode `/tools` retrouve toujours sa WebView pleine largeur.

## 1. Résumé de décision

Ajouter à la barre supérieure native trois commandes compactes pour contrôler les zones de travail : navigation à gauche, contexte à droite et panneau de travail en bas. Les icônes de la capture servent de référence pour ces commandes de visibilité; la capture est recadrée et ne spécifie ni leur comportement précis ni leur contenu.

Le logiciel possède déjà une barre de navigation gauche, un terminal transversal qui peut être docké en bas ou à droite, une disposition spéciale pour `/tools` et un panneau interne à Sites et médias. Le terminal transversal reste inchangé; le panneau utilitaire inférieur a son propre état et son propre terminal. Aucun des deux ne doit démarrer PowerShell en réponse à une restauration de disposition, ni réduire silencieusement la WebView.

### Décisions retenues pour le premier lot

1. Garder le rail de navigation gauche de 76 points visible. La commande gauche replie uniquement la navigation textuelle de 270 points.
2. Introduire un panneau contextuel droit en lecture seule, alimenté par le contexte réel de l’écran courant. Aucun état métier ne sera inventé pour remplir ce panneau.
3. Garder le terminal transversal existant dockable en bas ou à droite, partagé avec le contexte dans un hôte droit unique. Ajouter un second `Workspace` de terminal dans le panneau utilitaire inférieur, sans déplacer, fermer ou partager les sessions du premier.
4. Séparer la visibilité de chaque panneau de l’exécution de ses processus. **Panneau bas** et `Ctrl+J` n’arrêtent aucune session; le bouton explicite **Démarrer** ou **+** lance seulement une session du workspace sélectionné.
5. Persister les préférences de disposition dans les réglages SQLite globaux de l’application. Ne pas persister l’écran natif, le mode Atelier / Outils web, la sélection d’un élément, le focus clavier ou un processus terminal.
6. Pour `/tools`, garder la WebView pleine largeur et masquer les panneaux latéraux natifs. Le panneau inférieur et ses commandes restent accessibles; leur visibilité ne déclenche pas le protocole de sortie/sauvegarde de la page web.
7. En fenêtre étroite, calculer une disposition effective qui protège la zone centrale et la WebView. Une réduction automatique temporaire ne modifie pas la préférence mémorisée.
8. Le mode temporaire **Agrandir / Restaurer** du panneau droit actif remplace la vue centrale dans l’espace de travail, garde la navigation, et restitue la séparation sans changer la largeur normale mémorisée.

Le contenu initial retenu pour le panneau droit est un inspecteur en lecture seule. Il présente le titre de l’écran courant, le projet actif et son état de liaison, puis le résumé du module sélectionné quand l’écran dispose de ces données. Les autres écrans reçoivent un état vide explicite. Il n’ajoute ni commande métier ni état de sélection partagé.

### État de l’implémentation au 4 octobre 2026

- `src/layout.rs` porte les préférences versionnées, leurs valeurs bornées et le calcul de disposition effective selon la surface et la largeur disponible.
- La barre native expose les bascules de navigation, contexte et Terminal; le menu Affichage fournit des commandes textuelles. Paramètres expose les mêmes préférences et la remise à zéro.
- `src/terminal.rs` rend maintenant son contenu dans l’hôte choisi. Les contrôles de coque et `Ctrl+J` changent la visibilité sans démarrer PowerShell; le bouton **Démarrer** garde le démarrage explicite.
- L’hôte droit unique peut contenir le contexte et le terminal sous deux onglets. Sites ne reçoit pas de deuxième inspecteur global; `/tools` conserve son shell pleine largeur.
- Le calcul adaptatif relâche la largeur du contexte après son repli, suit la largeur du terminal quand les deux partagent l’hôte droit et ne réserve pas le rail absent de `/tools`.
- Les préférences sont stockées comme valeur JSON structurée dans `app_settings`, avec des largeurs distinctes pour le contexte et le terminal à droite. Un échec d’écriture est retenté une fois; s’il persiste, une bannière permet à l’utilisateur de relancer l’enregistrement. Les erreurs de lecture sont également visibles et n’empêchent pas l’application de démarrer.
- `rustfmt --edition 2024 --check` sur `src/app.rs`, `src/layout.rs` et `src/terminal.rs`, puis `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` sous bail partagé du scheduler (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`) réussissent sans avertissement. L’annotation de type ajoutée au code de diagnostics Tools déjà modifié dans le workspace a permis de lever son erreur d’inférence; aucun comportement n’a changé.
- `cargo test ... layout::tests` sous le même verrou réussit à 4/4 : relâche de largeur après repli, largeur du terminal dans l’hôte partagé, absence de réservation du rail sur `/tools` et zone centrale respectée à la largeur minimale déclarée. La suite complète n’a pas été exécutée.
- Le rendu dans la fenêtre Windows, le focus/DPI et les bounds réelles de WebView2 restent à qualifier.
- Les essais en fenêtre, le focus/DPI et les bounds de WebView2 ne sont pas encore vérifiés. Aucun résultat de compilation ne prouve ces propriétés visuelles.

## 2. Référence visuelle et lecture des captures

Les petites images montrent vraisemblablement trois boutons de disposition d’application de type IDE : barre gauche, panneau bas et barre droite. Il s’agit d’une interprétation visuelle, car les captures n’incluent ni infobulle ni libellé. Le plan reprend le motif de trois commandes, pas le reste de l’interface visible dans la seconde capture, qui inclut aussi recherche, profil et contrôles Windows.

Les commandes seront placées dans la barre egui de l’application, sous la barre de titre Windows existante. Le projet demande de conserver la barre de titre native; une barre de titre personnalisée, le glisser-déposer libre des panneaux, des zones flottantes et un mode « zen » ne font pas partie de cette tranche. Cette portée limitée réduit les problèmes de focus, de hit-testing et de fenêtres natives sans empêcher une évolution ultérieure fondée sur un besoin observé.

## 3. Base technique vérifiée

| Sujet | État du dépôt | Implication |
|---|---|---|
| Fenêtre | Taille initiale 1280 × 820 points, minimum 980 × 680 dans [`src/main.rs`](../src/main.rs). | La conception doit fonctionner au minimum déclaré sans hausser la contrainte de fenêtre par défaut. |
| Navigation gauche | Rail 76 points et panneau textuel 270 points dans [`src/app.rs`](../src/app.rs). Ce panneau contient les destinations, la recherche de modules, les modules et les ressources. | Le bouton gauche ne doit retirer que le panneau textuel. Le rail demeure le chemin de retour. |
| Terminal | [`src/terminal.rs`](../src/terminal.rs) fournit le workspace transversal existant et sert aussi de moteur au workspace séparé du panneau inférieur. Chaque workspace garde ses propres onglets, focus, parser VT et canaux de processus. | Garder les deux workspaces indépendants; la visibilité seule ne démarre ni n’arrête leurs sessions. |
| Ordre du rendu | [`src/app.rs`](../src/app.rs) dessine les barres supérieures et la navigation, puis le terminal, puis `CentralPanel`. Le terminal instancie lui-même un `TopBottomPanel` ou un `SidePanel` droit. | Un hôte droit partagé est nécessaire pour éviter deux `SidePanel::right` concurrents. Toutes les régions doivent réserver leur rectangle avant le contenu central. |
| `/tools` | `Screen::Tools` possède une barre de mode distincte; les onglets et la navigation native sont masqués. La WebView est bornée à la zone centrale restante. | La disposition native ne doit pas introduire un panneau latéral sur `/tools` ni forcer un changement d’écran. |
| Sites et médias | [`src/sites.rs`](../src/sites.rs) calcule déjà une séparation WebView / panneau agent-résultats dans la zone centrale. | Le panneau contextuel global ne doit pas s’ajouter automatiquement à cette séparation. Sites doit être une adaptation dédiée. |
| Réglages | [`src/storage.rs`](../src/storage.rs) fournit `app_settings` et des helpers texte. Le réglage `ui_density` montre le précédent de persistance des préférences. | Ajouter une préférence d’application sans migration de tables. Pour un objet JSON, utiliser un helper typé ou une sérialisation JSON structurée; `setting_text` est destiné à une valeur texte et ne doit pas recevoir par accident un JSON doublement encodé. |
| Persistance eframe | Le binaire n’active pas le mécanisme eframe de persistance de l’état de l’application. | La mémoire temporaire egui ne suffit pas pour restaurer les choix après redémarrage; SQLite reste l’autorité des préférences durables. |
| Référence UX | [`docs/interface-ui-ux-reference.md`](interface-ui-ux-reference.md) relève déjà la densité de la navigation et recommande d’éprouver la taille minimale et le DPI Windows. | La nouvelle zone ne doit pas aggraver la densité et doit être examinée dans une vraie fenêtre Windows. |

## 4. Contrat fonctionnel des trois commandes

| Commande | État contrôlé | Effet normal | Effet si l’espace est trop étroit |
|---|---|---|---|
| Gauche | Visibilité souhaitée de la navigation textuelle | Masque / restaure le panneau de 270 points. Le rail reste accessible. | Une réduction temporaire du panneau est possible seulement après calcul de la zone centrale; le choix mémorisé n’est pas écrasé. |
| Droite | Visibilité souhaitée du contexte inspecteur | Affiche / masque un panneau contextuel en lecture seule. Il partage son hôte avec l’onglet Terminal quand le terminal est docké à droite. | Le panneau contextuel peut être masqué dans la disposition effective; indiquer cette contrainte dans l’infobulle/état visuel et restaurer l’intention à l’élargissement. |
| Bas | Visibilité du panneau utilitaire inférieur | Affiche / masque ses onglets Terminal, Journal, Ports et Sortie. Son Terminal est indépendant de celui du panneau droit. Masquer le panneau ne termine pas ses processus. | Le terminal transversal conserve son propre bouton et son dock actuel; les deux terminaux peuvent être visibles simultanément sans partager de session. |

Les libellés accessibles et infobulles doivent être explicites : **Navigation**, **Contexte**, **Terminal** et **Panneau bas**. Les pictogrammes seuls ne suffisent pas. Une commande indique visuellement son état; une préférence momentanément supprimée pour contrainte de largeur reste distinguée de l’état réellement affiché.

La commande Terminal de la barre/menu et `Ctrl+J` contrôlent le terminal transversal existant. **Panneau bas** affiche ou masque le nouveau panneau sans lancer ni arrêter de processus. Dans son onglet Terminal, **Démarrer** ou **+** lance une session indépendante; masquer le panneau la laisse en cours.

### Comportement de l’hôte droit

Il existe au plus un seul conteneur droit egui par frame. Si le contexte et le terminal droit sont simultanément souhaités, l’hôte propose deux onglets, **Contexte** et **Terminal**. Si un seul contenu est disponible, l’onglet superflu n’est pas rendu. Changer d’onglet ne crée ni ne détruit de processus. L’état d’onglet actif est temporaire à la session; au démarrage, le contexte est sélectionné si disponible, sinon le Terminal.

## 5. Contrat du panneau contextuel droit

Le panneau droit n’est ni un second menu de navigation ni une copie réduite de l’écran principal. C’est un point d’inspection secondaire, piloté par une contribution de l’écran actif.

### Première version recommandée

- Définir une interface de présentation pure, par exemple `InspectorContent` / `InspectorViewModel`, construite à partir des valeurs déjà présentes dans l’état Desktop.
- Commencer par les types de contexte confirmés par le code : écran/destination active, module sélectionné (`selected_tool_id`) et projet courant lorsque l’écran l’expose. Ajouter les détails de projet ou de tâche uniquement si l’écran possède déjà une sélection sans ambiguïté.
- Afficher les informations qui aident à comprendre l’élément sélectionné, sans répéter intégralement le formulaire de module ou la navigation. Masquer les identifiants techniques par défaut; leur copie reste dans les commandes existantes.
- Pour un écran sans élément inspectable, présenter un état vide clair et court, ou désactiver la commande Contexte sur cet écran si aucun contenu utile ne peut être fourni. Ne pas inventer de tâches, de statuts ou de métadonnées.
- Le premier lot est en lecture seule : aucune action de mutation, d’exécution, d’association Studio / CapCut, de suppression ou d’écriture n’est ajoutée au panneau.
- Les vues Web Tools et Sites gardent leur propre contrat. `/tools` n’accepte pas de panneau natif droit; Sites conserve le panneau Agent / résultats existant au sein de sa surface.

Avant d’écrire les composants, l’étape de cadrage devra dresser une matrice `Screen → sélection existante → contenu utile → état vide`. Seules les lignes alimentées par des données réelles entrent dans le premier lot. Cette porte évite de généraliser prématurément les nombreux champs de sélection locaux d’`app.rs` en un faux état global.

## 6. Modèle d’état et persistance

### Séparer trois notions

1. **Préférence souhaitée** : ce que l’utilisateur a choisi, durable entre lancements.
2. **Disposition effective** : ce que la fenêtre peut afficher à sa taille actuelle, calculé à chaque frame sans écraser la préférence.
3. **État du processus** : terminal démarré, arrêté ou en arrêt; entièrement indépendant de l’affichage.

Une proposition de modèle, dans un petit module `src/layout.rs` ou `src/workbench_layout.rs` :

```text
LayoutPreferences {
  schema_version: 1,
  navigation_visible: true,
  context_visible: false,
  terminal_visible: false,
  terminal_dock: Bottom,
  navigation_width: 270.0,
  context_width: 300.0,
  terminal_right_width: 500.0,
  terminal_height: 300.0,
  utility_panel_height: 228.0,
}

EffectiveLayout {
  navigation_visible: bool,
  context_visible: bool,
  terminal_visible: bool,
  terminal_dock: Bottom | Right,
  reason_for_temporary_collapse: Option<...>,
}
```

Les valeurs de largeur/hauteur ci-dessus sont des valeurs de départ alignées sur le code existant ou des hypothèses de prototype; elles doivent être confirmées en points egui dans la fenêtre. Les bornes proposées sont navigation 220–340, contexte 260–420, terminal droit 330–840, terminal transversal en bas 170–45 % de la hauteur utile avec 300 points initiaux, et panneau utilitaire inférieur 135–380 avec 228 points initiaux. Aucun redimensionnement ne doit pousser le contenu central sous son minimum validé.

### Persister proprement

- Enregistrer un objet JSON versionné sous une clé unique telle que `desktop_layout_v1` dans `app_settings`.
- Utiliser une fonction de stockage structurée qui sérialise l’objet une seule fois. Ne pas détourner un helper texte en encodant le JSON objet comme une chaîne JSON.
- Appliquer `Default` si la clé est absente ou illisible; ignorer les versions inconnues avec un réglage sûr et signaler l’erreur sans arrêter l’application.
- À la lecture, rejeter `NaN`, l’infini, les largeurs négatives et les valeurs hors limites; borner les tailles avant de les fournir à egui.
- Écrire uniquement à la suite d’une interaction de l’utilisateur (visibilité, dock, redimensionnement confirmé) et regrouper les événements proches. Ne jamais exécuter une écriture SQLite à chaque frame.
- Ajouter **Réinitialiser la disposition** dans Paramètres ou au menu Affichage, avec valeurs par défaut décrites ci-dessus.
- La préférence est globale à l’application, pas par projet. Aucun `projectId`, `draftId`, contenu utilisateur ou secret n’entre dans cet objet.
- Le démarrage peut restaurer `terminal_visible=true` comme préférence d’affichage, mais le rendu ne lance jamais le shell. Si l’interface Terminal est visible sans session, elle montre l’état arrêté et le bouton existant **Démarrer**.
- Ne pas sauvegarder l’écran/mode, l’onglet primaire actif, le focus, la recherche non validée ou le processus ConPTY; cette limite reste conforme au plan hybride actuel.

## 7. Architecture de rendu recommandée

### Responsabilités

- **`layout.rs` (nouveau)** : types sérialisables, valeurs par défaut, validation/clamp, dérivation de la disposition effective depuis la taille et la surface courante. Fonctions pures testables.
- **`app.rs`** : lire les actions des commandes, calculer l’état effectif, construire les panneaux dans un ordre unique et fournir les contributions d’écran à l’inspecteur.
- **`terminal.rs`** : séparer `set_visible` / `toggle_visibility` de `open_and_start` et `stop`. Exposer une méthode qui rend les contenus dans un `egui::Ui` fourni par l’hôte, sans créer son propre `SidePanel` ou `TopBottomPanel` concurrent.
- **`storage.rs`** : ajouter lecture/écriture typée des préférences de disposition à l’aide de `app_settings`; les erreurs de préférence ne doivent pas empêcher le démarrage du logiciel.
- **`sites.rs` et `tools_web_workspace.rs`** : ne pas leur transférer l’autorité sur la disposition globale. Ils reçoivent le rectangle central calculé après réservation des panneaux et continuent de mettre à jour les bornes WebView via le mécanisme existant.

### Ordre des zones par frame

Conserver les barres applicatives supérieures et les avis de statut, puis rendre chaque panneau docké avant `CentralPanel`. L’ordre précis doit respecter les contraintes egui de la version verrouillée et rester stable pour les IDs : barre de menus/mode, onglets quand approprié, navigation gauche (rail puis volet), panneau bas, hôte droit partagé, puis contenu central. Sites continue à partager ce contenu central en interne. Les panneaux gardent des IDs egui constants afin de ne pas perdre leurs tailles à chaque changement d’écran.

Le rectangle central final est la source unique des bornes WebView2. Ne pas utiliser une `egui::Window` flottante au-dessus d’une WebView enfant Win32 : le rapport de validation documente déjà qu’une fenêtre flottante peut se faire recouvrir si sa place n’est pas réservée.

### `/tools` et Sites

- Sur `/tools`, masquer effectivement navigation et contexte, mais conserver leur préférence souhaitée. Revenir à l’atelier restaure le choix sans écrire une nouvelle préférence.
- Garder le terminal disponible depuis la barre Outils web. Une bascule de ses panneaux ne change pas `Screen::Tools`, n’appelle pas `request_prepare_hide` et n’altère pas l’état React.
- Si le terminal docké à droite est affiché dans `/tools`, son rectangle doit réduire explicitement la WebView et rester soumis aux seuils minimaux validés; ne jamais le superposer au-dessus.
- Sur Sites, ne pas afficher en plus le panneau global Contexte. Son panneau Agent / résultats est déjà la surface latérale de ce module. Le rail et la navigation sont rendus selon le contrat de l’écran actuel; aucun changement à `/tools` ou Sites ne doit être supposé depuis la seule règle native.
- La WebView conserve son profil, sa session et son cycle de vie. Les panneaux ne causent aucun rechargement ni recréation d’hôte.

## 8. Adaptation à la largeur et aux écrans

### Budget géométrique

Avec la fenêtre minimale de 980 points, le rail (76) et la navigation actuelle (270) laissent environ 634 points avant marges. Une zone contextuelle droite de 260–300 points ramènerait le centre à environ 334–374 points. Sites réserve déjà approximativement 280 points à ses commandes/résultats; son calcul actuel peut alors ramener la WebView à un rectangle trop petit. Ce risque existe avant même d’ajouter du contenu au panneau droit.

### Algorithme de réduction progressive

1. Mesurer la largeur utile après les barres supérieures, en points egui.
2. Respecter les préférences normales quand la largeur du centre reste au-dessus de la borne qualifiée.
3. Si l’inspecteur est responsable du dépassement, réduire jusqu’à sa largeur minimale puis le masquer temporairement dans la disposition effective.
4. Si le terminal est explicitement docké à droite, réserver sa largeur minimale et réduire temporairement la navigation textuelle avant de casser le contenu central; le rail reste présent.
5. Si l’utilisateur préfère la navigation et qu’aucun terminal droit n’est imposé, le contexte est la première zone latérale repliée.
6. Restaurer automatiquement la préférence souhaitée lorsque la fenêtre redevient assez large.
7. Ne jamais sauvegarder un état réduit automatiquement comme nouveau choix utilisateur. Indiquer l’état temporaire par l’infobulle et/ou l’état de la commande.

Les priorités ci-dessus sont une proposition à vérifier dans les tailles réelles. Le jalon doit établir un minimum de zone centrale par classe d’écran, au minimum Atelier générique, Sites et `/tools`. Si Sites exige un mode empilé pour les fenêtres étroites, le traiter comme une décision distincte plutôt que d’entasser une troisième colonne.

### Valeurs à prototyper, pas à figer par intuition

- Centre de travail : viser au moins 420 points pour les écrans natifs à formulaire; mesurer ceux qui exigent davantage.
- WebView dans Sites : définir un minimum de largeur utile après avoir vu une capture réelle de l’écran; ne pas déclarer 320 ou 400 comme vérité sans preuve.
- Terminal bas : préserver au moins la zone centrale utile et ne pas dépasser environ 45 % de la hauteur utile.
- Fenêtre : conserver 980 × 680 comme minimum de départ; toute hausse éventuelle doit être justifiée par les écrans et l’usage laptop.

## 9. Plan par lots et portes de sortie

### Lot 0 — cadrage produit et inventaire de contenu — réalisé

**Travail**

- Lister les écrans et les états de sélection existants dans `app.rs`, sans créer de state global.
- Remplir la matrice `écran / contenu inspectable / source actuelle / état vide / raison de masquer`.
- Décider l’icône, son libellé accessible, l’état par défaut et le traitement du terminal docké à droite.
- Définir les budgets minimaux de largeur/hauteur et l’ordre de réduction décrit ci-dessus.
- Fixer explicitement que `/tools` est pleine largeur pour les volets gauche/droit et que Sites garde sa division interne.

**Porte de sortie** : chaque bouton a une seule signification testable; le panneau droit a un contenu MVP réel; aucun écran n’invente de données.

### Lot 1 — modèle pur et stockage — code réalisé; tests de géométrie ciblés 4/4

**Travail**

- Ajouter `LayoutPreferences`, `EffectiveLayout`, versions de schéma, valeurs sûres et normalisation des dimensions.
- Ajouter sérialisation JSON structurée dans `app_settings`, gestion d’absence/corruption/version inconnue et remise à zéro.
- Implémenter la fonction pure qui dérive l’état effectif depuis les préférences, l’écran actif et la largeur/hauteur disponibles.
- Ajouter des tests unitaires sur les valeurs limites, la migration défaut, les données malformées et la réduction/restauration temporaire.

**Porte de sortie** : une préférence invalide ne fait pas échouer l’app; un redimensionnement ne modifie pas la préférence durable.

### Lot 2 — commandes de coque et accessibilité — code réalisé; essai clavier/visuel restant

**Travail**

- Ajouter les trois commandes dans la barre supérieure egui de l’Atelier, groupées dans une zone de disposition stable.
- Garder la barre de mode Tools dédiée; n’y exposer que les actions pertinentes, dont Terminal, sans fabriquer des bascules latérales inopérantes.
- Relier les commandes à des setters de préférences, et non à des appels de navigation ou au protocole WebView.
- Ajouter libellés accessibles, infobulles françaises, indication ouvert/fermé/temporairement contraint et navigation clavier.
- Ajouter les commandes correspondantes au menu Affichage en conservant ses destinations et l’action Terminal existantes.
- Ajouter une remise à zéro accessible dans Paramètres.

**Porte de sortie** : le bouton gauche masque seulement la navigation textuelle; aucune commande ne modifie l’écran courant.

### Lot 3 — hôte de panneaux et terminal transversal — code réalisé; essais dans la fenêtre restants

**Travail**

- Refactorer `Workspace::show` pour recevoir un `Ui` plutôt que construire des panneaux globaux.
- Distinguer le panneau Terminal visible, le terminal ayant le focus et le processus ConPTY en marche.
- Préserver l’ouverture explicite existante (bouton/menu/Ctrl+J) et les boutons Démarrer/Arrêter.
- Ajouter le rendu bottom ou onglet Terminal dans l’hôte droit selon `DockPosition`.
- Centraliser la visibilité/dock dans le layout; masquer le terminal ne coupe pas les canaux PTY et ne réinitialise pas parser, historique ou focus métier hors du focus clavier courant.
- Le workspace transversal conserve une instance et son cycle PTY; le workspace du panneau inférieur est une instance distincte avec ses propres onglets et shell.

**Porte de sortie** : terminal déplacé, masqué et restauré conserve la session courante; affichage d’une préférence persistée au démarrage ne lance aucun shell.

### Lot 4 — contexte droit — MVP lecture seule réalisé

**Travail**

- Définir le view-model/read-only contribution du screen actif.
- Implémenter uniquement les écrans retenus au Lot 0 avec données disponibles; fournir un état vide honnête ailleurs.
- Ajouter les onglets Context / Terminal dans le cas de partage à droite.
- Vérifier que les détails de l’inspecteur ne modifient aucun projectId/draftId, formulaire, tâche, liaison ou autorité SQLite/D1.

**Porte de sortie** : le panneau donne un détail utile et distinct du contenu principal; tous les états sont issus de données confirmées.

### Lot 5 — intégration responsive et WebView — calcul intégré; validation réelle restante

**Travail**

- Remplacer les `SidePanel`/`TopBottomPanel` autonomes par une composition unique à IDs stables et ordre déterministe.
- Alimenter la WebView Tools/Sites avec le rectangle central final après application des panneaux.
- Tester les contraintes automatiques et l’indication de préférence temporairement masquée.
- Tester changements Atelier ↔ Tools, Sites ↔ autres écrans et changements de dock du terminal sans reload ou safe-hide non demandé.

**Porte de sortie** : aucune fenêtre native ne recouvre une WebView; aucun état de préférences n’est écrasé lors d’un changement de surface.

### Lot 6 — qualification Windows et réception — en attente

**Travail**

- Build et tests Rust ciblés sous le scheduler partagé et son verrou Cargo; ne pas lancer de validations lourdes hors bail.
- Produire des captures de fenêtre courante à 980 × 680, 1280 × 820 et une taille large, avec tailles DPI Windows 100 %, 125 % et 150 %.
- Vérifier navigation clavier/focus, tailles, redimensionnement, états vides, restauration SQLite et panneau terminal réel.
- Inspecter WebView2 réelle pour bounds, focus, z-order et retour après redimensionnement; une capture egui seule n’est pas suffisante.
- Mettre à jour le rapport `desktop-hybrid-validation.md` avec distinction entre tests purs, build, capture egui et essais réels WebView2.

**Porte de sortie** : tous les critères d’acceptation ci-dessous sont démontrés; les limites qui ne le sont pas restent clairement marquées non vérifiées.

## 10. Matrice de validation future

### États et transitions

- Les combinaisons de visibilité de la navigation, du contexte, du terminal transversal et du panneau inférieur sont exercées sur les écrans où ces contenus existent.
- Rail gauche reste utilisable quand la navigation est repliée; réouverture restaure le même écran et ne perd pas la recherche si elle doit être conservée.
- Masquer/réafficher chacun des deux workspaces pendant un processus actif ne termine pas le processus correspondant; l’arrêt explicite ne touche que cette session.
- Le menu, les deux commandes terminal et `Ctrl+J` ont un comportement cohérent; les commandes de panneaux ne déclenchent pas `start_if_needed`.
- Terminal transversal dock Bottom → Right → Bottom garde ses propres onglets; le terminal inférieur garde les siens, même quand les deux hôtes sont visibles.
- `/tools` reste le même écran durant toute bascule de panneaux; aucune demande d’accusé de sauvegarde, fermeture ou recréation WebView n’est déclenchée.
- Sites ne reçoit pas un inspecteur global en plus de son panneau interne; sa WebView est repositionnée et redimensionnée à partir du rectangle central réel.

### Persistance et résilience

- Fermer/rouvrir l’app restaure visibilité et dimensions prévues mais jamais une session PowerShell.
- Une clé absente donne la disposition de compatibilité : navigation ouverte, inspecteur fermé, terminal caché, dock Terminal en bas.
- JSON tronqué, version future ou dimensions absurdes donnent une disposition bornée et n’empêchent pas l’ouverture de la fenêtre.
- Une erreur d’écriture ne ferme pas l’application ni ne bloque une interaction; l’application tente un nouvel enregistrement après deux secondes, puis expose une action explicite pour réessayer si l’échec persiste.
- Réinitialiser puis redémarrer confirme les valeurs par défaut.
- Aucune préférence ne varie en fonction de `projectId` et aucune donnée de layout n’est écrite dans les autorités métier web.

### Géométrie et WebView

- Essayer Atelier/Home, écran Module, Projets, Sites et `/tools` à 980 × 680 et 1280 × 820 points, avec les volets repliés et ouverts.
- Contrôler le terminal bas à sa hauteur minimale et maximale, le terminal droit au minimum de largeur, et une fenêtre redimensionnée à chaud.
- Contrôler DPI 100/125/150 %, focus souris/clavier, retour de focus après changement d’onglet et commande clavier.
- Pour chaque WebView réelle, vérifier les bounds Win32, l’absence de recouvrement, la visibilité durant confirmation modale, le focus et les changements de résolution.
- Comparer les largeurs réellement reçues par la WebView à celles annoncées par le calcul; ne pas déduire les points egui depuis le seul nombre de pixels du screenshot.

## 11. Critères d’acceptation

Le lot est recevable quand :

1. Les trois commandes fonctionnent et ont des libellés/infobulles compréhensibles.
2. Le rail gauche reste une voie de récupération quand son panneau textuel est masqué.
3. Le panneau droit affiche un contexte réel en lecture seule ou un état vide explicite; il n’ajoute aucune capacité métier.
4. Le terminal transversal et le terminal du panneau inférieur ont des workspaces et sessions indépendants; un hôte droit au plus existe et chaque shell démarre par une action explicite.
5. Les changements de visibilité ne démarrent ni n’arrêtent aucun terminal et ne relancent ni ne ferment la WebView.
6. L’application restaure les préférences sans restaurer le mode/écran ni lancer PowerShell.
7. La fenêtre minimale conserve une zone de travail exploitable; les préférences sont restaurées lorsque l’espace le permet.
8. Sites et `/tools` gardent leurs dispositions et autorités de persistance actuelles; aucune synchronisation de données n’est introduite.
9. Les tailles, le focus et la superposition WebView2 sont vérifiés dans une vraie fenêtre Windows et le rapport sépare cette preuve des tests unitaires.

## 12. Risques principaux et réponses

| Risque | Niveau | Réponse de conception |
|---|---|---|
| Réduction excessive du contenu central par la colonne droite | Élevé | Règle de disposition effective avec collapse temporaire, seuils par surface et essais à 980 points. |
| Deux SidePanel droits egui se chevauchent ou changent de taille | Élevé | Un hôte droit contrôlé par la coque; terminal fourni comme contenu, pas comme panneau externe. |
| Confusion ou partage accidentel entre les deux terminaux | Élevé | Deux instances `Workspace` séparées; seules les sessions du terminal inférieur sont rendues dans le panneau inférieur; **Démarrer** et **+** restent explicites. |
| Inspecteur vide ou répétant la navigation | Moyen/élevé | Matrice de contenu avant implémentation; lecture seule alimentée par l’écran; ne pas afficher le volet sans raison utile. |
| WebView enfant recouvre ou conserve de mauvaises bornes | Élevé | Calcul central unique avant `sync_browser`, contrôles réels de bounds/z-order/focus. |
| États désirés et états adaptatifs confondus | Moyen/élevé | Deux modèles distincts (`LayoutPreferences` / `EffectiveLayout`) et indication d’une réduction temporaire. |
| Préférences corrompues bloquent l’app | Moyen | Défaut non fatal, JSON versionné, valeurs numériques validées/clampées et réinitialisation. |
| Test de capture considéré comme preuve WebView | Élevé | Rapport à quatre niveaux : tests purs, compilation, capture egui, essai WebView2 active en fenêtre réelle. |

## 13. Hors périmètre de cette tranche

- Barre de titre Windows personnalisée ou copie pixel par pixel de l’application visible dans la capture.
- Docking libre par glisser-déposer, panneaux flottants, panneaux imbriqués ou layouts nommés multiples.
- Refonte des dix-huit modules, de `/tools`, de Sites ou de l’identité visuelle générale.
- Nouveau système de sélection global des objets métier ou de synchronisation entre SQLite, D1 et IndexedDB.
- Commandes agent/CLI pour manipuler l’interface, JavaScript WebView libre ou terminal exposé à l’agent.
- Démarrage/restauration d’un processus PowerShell par l’état visuel mémorisé.
- Modification de la taille minimum de fenêtre avant que les seuils mesurés prouvent sa nécessité.

## 14. Références

- [Plan hybride Desktop et `/tools`](desktop-hybrid-plan.md) — cible de la fenêtre et limites des deux surfaces.
- [Rapport de validation hybride](desktop-hybrid-validation.md) — état vérifié de WebView, terminal et preuves encore manquantes.
- [Référence UI/UX Desktop](interface-ui-ux-reference.md) — contraintes du shell, taille/DPI et recommandations de contenu.
- [`src/app.rs`](../src/app.rs), [`src/layout.rs`](../src/layout.rs), [`src/terminal.rs`](../src/terminal.rs), [`src/sites.rs`](../src/sites.rs), [`src/storage.rs`](../src/storage.rs), [`src/main.rs`](../src/main.rs) — points d’entrée techniques observés.
- [Disposition VS Code](https://code.visualstudio.com/docs/configure/custom-layout) — référence de comportement des commandes, pas spécification de parité.
- [Panneaux egui 0.33.3](https://docs.rs/egui/0.33.3/src/egui/containers/panel.rs.html), [API Wry 0.57](https://docs.rs/wry/0.57.0/wry/struct.WebView.html), [contrôleur Win32 WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller) — contraintes de panneaux et bornes WebView.
