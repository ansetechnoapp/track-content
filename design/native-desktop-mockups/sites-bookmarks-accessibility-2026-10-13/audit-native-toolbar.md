# Audit de la barre native des favoris CEF — 13 octobre 2026

## Lecture de la vidéo fournie

À 0,5 s, la barre Chrome native est visible au-dessus de la page : elle contient des dossiers et des favoris avec leurs noms. À 12,5 s, le menu natif d’un dossier expose l’ouverture de tous ses éléments, le renommage, couper/copier/coller, la suppression, **Ajouter une page**, **Ajouter un dossier** et l’ouverture du gestionnaire. Le sous-menu **Barre de favoris** permet **Toujours afficher**, **Toujours masquer** et **Afficher uniquement dans un nouvel onglet**. C’est cette interface Chromium existante que la demande vise.

Les images extraites pour comparer la référence sont [la barre visible](../../../work/gui-diagnostics/native-bookmark-video-2026-10-13/frame-0005s.png) et [les commandes natives du dossier](../../../work/gui-diagnostics/native-bookmark-video-2026-10-13/frame-12s.png). Elles proviennent de la vidéo utilisateur; les libellés de favoris n’ont pas été recopiés dans le produit.

## Demande vérifiée

La vidéo montre la barre de favoris native de Chrome : titres visibles, dossiers et leur menu, ainsi que l’accès au gestionnaire du navigateur. La demande de l’utilisateur est d’utiliser cette barre dans le navigateur intégré. Une rangée de favoris construite par Track Content ne convient pas.

## Résultat dans le dépôt et le SDK installé

- L’hôte actuel est `native/track-content-desktop/browser-runtime/src/host.rs`. `create_browser()` utilise `WindowInfo::set_as_child(...)` puis `browser_host_create_browser(...)` pour insérer les pages CEF dans le HWND du dock.
- Les en-têtes du SDK CEF 154.0.34 installé définissent `CefBrowserView::GetChromeToolbar()` et `CefBrowserViewDelegate::GetChromeToolbarType()`. Le type CEF par défaut est `CEF_CTT_NONE`; les choix disponibles sont `CEF_CTT_NORMAL` et `CEF_CTT_LOCATION`.
- `CefBrowserHost::CreateBrowser` ne reçoit pas de `CefBrowserViewDelegate`. Dans le chemin natif-enfant de CEF, `ChildBrowserViewDelegate` conserve le défaut `CEF_CTT_NONE`; la barre Chrome n’est donc pas exposée par le BrowserView actuellement créé.
- L’API `GetChromeToolbar()` indique que la barre n’est disponible qu’après l’ajout d’un BrowserView à une `CefWindow`. La voie publique CEF pour composer ce BrowserView passe par `CefBrowserView::CreateBrowserView` et une `CefWindow`; `CefWindow::CreateTopLevelWindow` est l’API publique de création de fenêtre et n’accepte pas le HWND egui comme parent.
- Le contrat public expose un type générique **Chrome toolbar** (`NONE`, `NORMAL`, `LOCATION`), pas un contrôle distinct nommé *Bookmark Bar*. Un prototype CEF Views doit encore confirmer que le profil affiche la rangée de favoris et ses menus comme dans la vidéo, tout en évitant de dupliquer l’adresse et les commandes déjà présentes dans le dock.
- La capture [du navigateur intégré après correction du protocole](baseline-current-protocol-fixed.png) confirme l’état visuel courant : les commandes compactes de Track Content et la page CEF sont visibles, aucune barre Chromium native n’est affichée. Cette capture n’est pas une preuve de la fonctionnalité souhaitée.

## Vérification post-build du dock

Le binaire de diagnostic compilé pour cette vérification (`9914e96328d36bf191137ce940465ada6ee76ebe4331aaeb8e47409763ed7ca3`) montre encore l’absence de barre native dans le [dock après les mouvements continus](../../../work/gui-diagnostics/native-bookmark-native-bar-2026-10-13/stress.png). Le contrôle du dock droit a validé le rendu Chromium avant et après redimensionnement : 240 déplacements, zéro frame hors panneau et pixels de la page présents. Les captures [initiale](../../../work/gui-diagnostics/native-bookmark-native-bar-2026-10-13/initial.png) et [après stress](../../../work/gui-diagnostics/native-bookmark-native-bar-2026-10-13/stress.png) viennent de ce binaire.

Le dock inférieur a passé la vérification géométrique dans `bottom-geometry/bottom-browser-geometry.json` : 240 déplacements, zéro frame mal placée, dimensions demandées et mesurées identiques, hauteur enregistrée 500 points. La capture de pixels inférieure n’est pas validée (`pixels_validated: false`); la tentative avec capture réelle a expiré à l’étape 0. Elle ne sert donc pas de preuve visuelle du dock inférieur.

## Proposition personnalisée retirée

Une maquette et un prototype egui de rangée persistée ont été préparés par erreur après la première lecture de la demande. Ils ont été retirés du code actif et ne sont ni la cible produit ni une preuve d’accessibilité.

## État initial et suite envisagée

Le gestionnaire `chrome://bookmarks/`, la migration de l’ancienne liste, la synchronisation diagnostique du profil et la suite Rust (345 réussis, 0 échec, 1 ignoré) restent disponibles. La barre native dans le dock n’est pas livrée : il faut d’abord prouver le rendu exact avec un BrowserView CEF Views, puis faire évoluer l’hébergement et qualifier le profil, l’adresse, les onglets, Flow et le redimensionnement. Il ne faut pas réintroduire le prototype egui ni rattacher une fenêtre Chrome/Edge externe par `SetParent`.

Sources CEF primaires : [CefBrowserView](https://github.com/chromiumembedded/cef/blob/master/include/views/cef_browser_view.h), [CefBrowserViewDelegate](https://github.com/chromiumembedded/cef/blob/master/include/views/cef_browser_view_delegate.h), [CefWindow](https://github.com/chromiumembedded/cef/blob/master/include/views/cef_window.h), [route native enfant CEF](https://github.com/chromiumembedded/cef/blob/master/libcef/browser/chrome/views/chrome_child_window.cc).

## Qualification ultérieure du 13 octobre

L’état ci-dessus documente l’hôte initial, désormais remplacé. Le prototype CEF Views a confirmé le type popup sans `BookmarkBarView`. L’interface Chrome normale créée par le composant CEF possède cette vue native; elle est maintenant hébergée dans un conteneur enfant appartenant au même composant. Le profil et les callbacks CEF restent conservés. Windows UI Automation mesure la toolbar, et le conteneur découpe physiquement les onglets horizontaux. Cela corrige la bande grise signalée par l’utilisateur. Les maquettes retenues, les contrôles des deux docks et les captures réelles sont dans [la revue actuelle](../cef-native-bookmark-bar-2026-10-13/README.md). Aucune barre de favoris egui ni fenêtre Chrome externe n’est utilisée.
