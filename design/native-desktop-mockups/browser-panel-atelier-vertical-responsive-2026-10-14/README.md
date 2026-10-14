# Navigateur intégré — Atelier avec onglets verticaux adaptatifs — 14 octobre 2026

**Mise à jour du 14 octobre — consigne ultérieure :** la demande sur la [page active directe](../browser-direct-page-2026-10-14/README.md) remplace ici la conservation du champ d’adresse egui et de **Aller** en mode de repli, ainsi que du statut informatif de lecture réussie des favoris. Ces contrôles de secours sont retirés. Le rail vertical reste la liste des pages CEF et la barre Chromium native reste la seule barre d’adresse.

**Statut : direction approuvée par l’utilisateur le 14 octobre 2026; interface intégrée et revue visuellement sur le build final.** La direction « Atelier de repérage » retenue est conservée; les pages deviennent un rail vertical inspiré des références Zen Browser fournies. Le code reprend cette composition sans inventer d’onglets ni dupliquer le chrome CEF.

## Maquette

![Dock large — noms de pages et poignée de redimensionnement](atelier-vertical-large.png)

![Rail resserré — titres raccourcis pendant le redimensionnement](atelier-vertical-rail-resize.png)

![Dock compact — rail d’icônes et zone web préservée](atelier-vertical-compact.png)

La maquette interactive complète est disponible dans le fil de revue. La capture intermédiaire montre le rail ramené à 128 px : les sous-titres disparaissent, les noms se tronquent et la page web gagne la largeur libérée. Les quatre titres de pages sont des exemples de contenu afin de rendre le comportement du rail visible.

## Comportement proposé

- **320–559 px :** rail compact de 44 px, icônes seules et fermeture de la page active. Les titres restent accessibles au focus et au survol; l’espace restant va à la page web.
- **560 px et plus :** rail titré, largeur initiale de 176 px. Une poignée clavier et souris permet de le redimensionner de 44 à 220 px; les sous-titres disparaissent d’abord, puis les titres se tronquent et le rail se replie en icônes sous 106 px.
- Si le rail d’un dock large est lui-même ramené sous 106 px, son en-tête passe aussi en mode compact; le bouton + et les icônes restent dans la largeur utile, sans recouvrir la poignée.
- **À toute largeur :** les onglets du panneau, les actions Favoris/Ouvrir et le contexte Flow restent en place. Le rail ne réduit pas le contenu web sous 250 px dans la plage illustrée.
- Les images et la barre d’adresse à l’intérieur de la zone Chromium restent une intention de chrome CEF, pas une preuve du build actuellement ouvert.

## Références

- [Proposition Atelier V2](../browser-panel-redesign-v2-2026-10-14/atelier-de-reperage.png)
- Captures Zen Browser et enregistrement de redimensionnement fournis dans la demande utilisateur (conservés à leurs emplacements d’origine).

## Correspondance avec l’application existante

La capture préalable [du panneau droit à 1280 × 820](baseline-current-build-1280x820.png) vient du binaire courant de développement, SHA-256 `383D58BF8D5EB19C3C38E75F974D432E70715AF3B52F574F8B9776013AEC9A36`. Le framebuffer montre l’accueil avec l’onglet de panneau Navigateur actif, le titre Navigateur intégré, les actions Favoris et Ouvrir, les commandes de navigation, le champ Adresse Web ou chrome://bookmarks/, Aller, le statut des favoris, l’état WebView2, l’avertissement de projet, l’en-tête Onglets avec +, puis un viewport sans page. Le processus CEF n’était pas initialisé; cette image ne montre donc pas les pixels du chrome CEF.

Le même code courant a aussi été capturé avant modification sur les surfaces diagnostiques Flow à [1280 × 820](pre-implementation-flow-1280x820/sites-flow-dock.png) et [980 × 680](pre-implementation-flow-980x680/sites-flow-dock.png). Elles utilisent un profil temporaire isolé avec projet synthétique inactif; leurs manifestes indiquent que la révision de fixture n’a pas changé et qu’aucun plan ou média réel n’a été créé. Ces images montrent les libellés et gardes Flow réels : Sélectionner les médias et Importer (0) sont désactivés sans contexte prêt, Choisir un projet reste disponible, l’erreur de synchronisation des favoris garde Réessayer, et l’aperçu précise qu’aucun navigateur Flow n’est connecté. Le rail compact de 44 px ne montre qu’un bouton + parce qu’aucune page n’est ouverte.

Avant la refonte, le shell dessinait l’onglet du panneau; `Workspace::compact_browser_ui` dessinait les actions, le champ d’adresse, les statuts et le viewport; `Workspace::browser_page_tabs_ui` dessinait une liste fixe de pages; `FlowBrowser` fournissait les `PageInfo` et leurs actions. Ce rail précédent mesurait 180 px au-dessus de 560 px et tombait à 44 px en dessous, avec des numéros comme repères compacts.

La planche est un état Flow illustratif : les quatre titres de pages sont des exemples, pas des onglets observés. Les captures pré-code confirment un état Flow projectless sans page ouverte. L’implémentation lira les vrais titres, URL et identifiants CEF; elle conservera l’état vide sans ajouter de faux onglet. La carte Flow et ses contrôles de projet, de sélection et d’import n’apparaîtront que dans leur contexte Flow existant. Leur visibilité et leurs préconditions resteront celles du code. La ligne d’adresse, l’étoile, les favoris, les dossiers et le menu de la maquette restent une intention pour CEF; aucun de ces contrôles ne sera recopié dans egui. Le champ Adresse Web et le bouton Aller déjà présents dans le mode navigateur de repli seront conservés.

### Contrat visuel d’implémentation

- Conserver l’onglet de panneau, le titre Navigateur intégré, Favoris, Ouvrir, Aller, l’adresse, les statuts, les erreurs, les gardes Flow, la création, la sélection, la fermeture et le défilement vertical des pages.
- Largeur initiale du rail : 176 px à partir du seuil de 560 px; poignée clavier et souris entre 44 et 220 px, en gardant au moins 250 px au viewport Chromium. Sous 560 px, replier automatiquement à 44 px sans perdre la largeur choisie pour le prochain dock large.
- À 160 px et plus, afficher titre et sous-titre dérivé de l’adresse; sous 160 px, cacher le sous-titre et tronquer le titre; sous 106 px, afficher uniquement l’icône et fournir le titre et l’adresse au survol et au focus.
- La carte Flow conserve les libellés et actions exacts : Choisir un projet, Sélectionner les médias, Importer (n) et Médias du projet. Ne jamais les afficher ou les activer hors de leurs gardes actuelles.
- Utiliser les tokens visuels clair/sombre de l’application pour surfaces, texte, sélection et bordures; réserver l’accent chaud au repère Flow. Le changement de largeur suit directement le pointeur, sans animation décorative ni temporisation du déplacement.
- Le HWND CEF reste propriétaire de son chrome et de son contenu. Ne pas placer de widgets egui au-dessus de sa zone de saisie ni modifier ses règles de placement Win32.

### Code intégré et état de vérification

- `src/sites/browser_tab_rail.rs` contient le rail, ses seuils adaptatifs, ses lignes de pages basées sur les identifiants/titres/URL CEF et sa poignée clavier/souris. La zone du séparateur reste dans le rail; le viewport démarre après elle. Le badge de fermeture compact reste dans l’angle de l’icône et laisse le repère lisible.
- `Workspace::compact_browser_ui` compose l’en-tête, aligne Favoris/Ouvrir à droite quand la largeur le permet et les replie sous le titre en mode étroit; le champ Adresse Web et les états d’erreur restent en place. La nouvelle carte Flow regroupe projet, sélection et import sans copier les contrôles d’adresse CEF.
- L’en-tête du panneau et l’état vide reprennent la hiérarchie de la proposition. Le style utilise les couleurs de thème clair/sombre. La sélection, le scroll, la fermeture et la création restent raccordés aux actions CEF existantes.
- Le build `gui-diagnostics` corrigé a réussi le 14 octobre à 02:57 UTC. Son SHA-256 est `ca657c25fe7eb8538a5b16543704d9521c9dc5323b40f7364eb54c439f57d226`. L’audit a corrigé le mode du rail lorsque celui-ci est redimensionné au minimum, ajouté un indicateur de focus clavier visible et rétabli le mode CEF lors de l’activation d’une page. Aucun test automatisé n’a été lancé.
- Sept captures de ce même binaire, chacune sur un profil temporaire isolé et un projet vide, sont dans [post-build-ca657c2](post-build-ca657c2/). Elles couvrent Flow à 1280 × 820 et 980 × 680, le navigateur à onglets à ces deux dimensions, le navigateur générique et une page Favoris active dans les rails compacts à 1280 × 820 et 980 × 680. La revue confirme le rail large, son repli à 44 px, le titre avec et sans carte Flow, l’état actif et l’état vide sans faux onglet. Les manifestes conservent `actionParityTested: false` et `releasePackageTested: false`. Le captureur montre le framebuffer egui seulement : le contenu et le chrome de la fenêtre enfant CEF restent non observés.
- Les dossiers `post-build-808cace`, `post-build-ffbbc5a`, `post-build-170101d` et `post-build-d3fabb8` documentent les itérations précédentes; la revue du code final utilise `post-build-ca657c2`.

## Revue

L’utilisateur a validé la direction et demandé l’implémentation minutieuse. La comparaison code–maquette et l’inspection visuelle des sept framebuffer egui sont terminées. Le contenu et le chrome CEF ne sont pas couverts par ce captureur; le déplacement réel de la poignée et le cycle de fermeture n’ont pas fait l’objet d’une interaction automatisée.
