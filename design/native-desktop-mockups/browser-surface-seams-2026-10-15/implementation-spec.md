# Spécification — raccords plein cadre de la surface Chromium

## Page, état et preuves

- **Page :** `Screen::Browser`, Navigateur intégré.
- **État de référence utilisateur :** fenêtre 1919 × 1032, rail gauche ouvert, session **Personnel**, onglet **Google** actif, bandeau Flow, page Google dans CEF et avertissement inférieur visible.
- **État post-build :** la capture native [1280 × 820](post-build-egui-1280x820.png) provient du build diagnostic `a231f7bb21526598f2e7e81286777f5b5ad508205bf3c7c829f4a166fc8c822a`. Elle montre **Screen::Browser**, deux onglets Google restaurés, des actions média/Favoris à icône seule et le panneau masqué. Le framebuffer egui n’inclut pas les pixels CEF; un endpoint CDP n’était pas actif en mode navigateur manuel.
- **Capture de référence :** `baseline-user-capture.png`, fournie par l’utilisateur sans annotations; `reference-user-annotations.png` identifie les raccords. Leur empreinte de build n’est pas visible. La vérification live initiale retournait `running: false`; l’application a ensuite été ouverte sur le build compilé pour la capture post-build.
- **Correspondance code–capture :** `app.rs` utilise une `CentralPanel` pleine largeur pour `Screen::Browser`; `workspace_screens_ui.rs::browser_screen` laisse les insets à zéro; `sites.rs::navigator_browser_screen_ui` reçoit le rectangle principal, crée le bandeau de 66 px et transmet son rectangle CEF à la synchronisation native. Dans la capture utilisateur, le rail finit à `x=220`, le bandeau à `y=89` et le panneau disponible à `y=990`; l’ancien CEF commençait à `x=233,y=100` et finissait à `x=1906,y=976`, ce qui correspond aux retraits de 12 px et 10 px du code antérieur.

## Inventaire des éléments visibles

| Zone | Texte et commandes conservés | Source du comportement |
|---|---|---|
| Rail gauche | Sources, Navigateur intégré, Session, Personnel, Onglets, compteur `01`, `+`, onglet Google, menu et fermeture | `BrowserTabRail::show_navigator` et `session_controls` dans `sites/browser_tab_rail.rs` |
| Bandeau Flow | Flow, Projet cible, Une minute pour commencer; sélection média, import, Favoris et retour par icône seule dans la capture post-build | `navigator_toolbar_ui` dans `sites.rs`; actions média dans `sites/flow_browser/ui.rs` |
| CEF | Navigation Chromium, adresse google.com, favoris Track Content, commandes Google et pied de page Bénin | Vue enfant CEF existante; la barre et la page restent la propriété de Chromium |
| Avertissement inférieur | Les données métier de ce projet ne sont pas importées dans Desktop; Fermer | État déjà visible dans la capture; hors de la nouvelle géométrie CEF |

Aucun contrôle, texte, statut, action, donnée ou état n’est ajouté, supprimé, renommé ou déplacé dans le rail ou le bandeau. Le rectangle de la page web est la seule zone qui change.

## Géométrie proposée

Laisser la surface CEF occuper toute la largeur principale, du bord droit du rail au bord droit disponible. Son sommet suit le bandeau Flow, ou le bas des messages temporaires existants s’il y en a. Son bord inférieur rejoint le panneau d’avertissement ou le bas disponible.

Sur la capture de référence, le viewport CEF actuel est `x=233..1906`, `y=100..976`; la cible est `x=220..1918`, `y=89..989`. Supprimer les marges externes de 12 px à gauche, à droite et en bas, les 10 px ajoutés au-dessus en l’absence de messages, l’arrondi de 4 px et le trait de cadre. La page blanche s’arrête exactement au bord des surfaces natives adjacentes, sans bande de couleur de fond entre elles.

Implémentation faite dans `sites.rs::navigator_browser_screen_ui` : calculer le sommet comme `max(transient_bottom, body_rect.top())`, borné au bas du panneau; prendre `main_rect.left()` et `main_rect.right_bottom()` pour les autres limites; peindre un fond blanc rectangulaire sans trait; puis transmettre ce rectangle sans retrait au viewport CEF. Les statuts temporaires gardent leur rendu et restent avant la page; aucun comportement métier ne change. Le build diagnostic compile avec SHA-256 `a231f7bb21526598f2e7e81286777f5b5ad508205bf3c7c829f4a166fc8c822a`.

## Revue de la maquette

`proposed-flush-surface.png` est un composite déterministe : la page Chromium et l’état à un onglet viennent de la capture utilisateur; les icônes du bandeau viennent du cliché natif post-build. Les labels de la capture d’origine ont été identifiés comme antérieurs au rendu à icône seule du code courant. Le cliché post-build confirme la coque egui et le fond du viewport jusqu’aux limites de la zone disponible. Les pixels CEF et son placement enfant exact n’ont pas été observés après build, car le mode manuel n’expose pas CDP; le contenu de page du composite n’est donc pas présenté comme capture live.

## Vérification de suivi — capture utilisateur du 15 octobre 2026

La capture `followup-user-capture-top-gap.png` confirme qu’après la première version du correctif, `NAVIGATOR_STONE` restait visible entre le bandeau (fin à `y=88`) et la barre Chromium (début à `y=103`), soit 14 px. L’espace provenait de `transient.min_rect()` lorsqu’aucun widget d’état n’était peint. Le code suit maintenant un indicateur explicite de contenu visible : le rectangle CEF commence au sommet de la zone de corps si aucun statut n’est affiché et au bas réel du statut dans les autres états. La maquette locale `proposed-top-seam-detail.png` illustre la correction pour l’état sans statut.

Le build diagnostic du code corrigé compile avec SHA-256 `53c06ceedb0119e6eed90f225221cd240a5f75b1350bd3d66c2e06f921b83e92`. `rustfmt --check` et `git diff --check` passent. Pas de tests ajoutés ni lancés. Limite de preuve : la capture de référence reste celle fournie par l’utilisateur; la fenêtre n’était pas ouverte au moment du build, et le mode navigateur manuel ne fournit pas de pixels CEF via `agent-control`.