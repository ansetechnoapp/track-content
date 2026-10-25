# Navigation unifiée — espaces dans Navigateur

**Statut :** navigation compilée; le bundle de diagnostic `8dd9b8b9b1a810df273e5803bd7ec8b1d9783b595828103df19676d2a9135bf2` contient le runtime CEF protocole 6 avec codecs, et `latest.json` le référence. Le runtime source est également au protocole 6; l’ancien protocole 5 est archivé. Les erreurs du panneau existant gardent leur provenance; les notifications persistent jusqu’à fermeture, les erreurs d’état jusqu’à résolution, et **Réessayer** ne concerne que Flow. La suite Desktop complète passe (471 réussis, 0 échec, 2 ignorés); la suite CEF Release précédente passe 15/15. Le raccourci Windows n’a pas été activé; aucune fenêtre n’a été qualifiée avec ce build.

Les trois vues gardent l’écran **Navigateur** comme enveloppe. Le groupe **ESPACES** est intégré au rail Navigateur existant au-dessus des sessions; dans Outils web et HyperFrames Studio, un rail interne donne accès aux mêmes vues. La barre globale **Espace / projet** reste en place. Les sessions et onglets Web sont conservés dans l’état Navigateur et masqués dans les vues locales.

Les images sont des compositions déterministes en SVG exportées en PNG, au format de fenêtre `1920 × 1032`. Elles illustrent la disposition implémentée, mais ne sont pas des captures de l’application compilée. Les textes et états métier reprennent le code actuel et les captures; l’image Navigateur reproduit la page Google et les valeurs visibles dans la capture utilisateur, dont le build n’est pas identifié.

## Maquettes des trois vues

### Navigateur — session Web `Personnel`

![Maquette Navigateur à 1920 × 1032](./navigateur-web-proposal-1920x1032.png)

### Outils web — service local à vérifier

![Maquette Outils web à 1920 × 1032](./outils-web-proposal-1920x1032.png)

### HyperFrames Studio — hors ligne, espace absent

![Maquette HyperFrames Studio à 1920 × 1032](./hyperframes-studio-proposal-1920x1032.png)

## Comparaison avec les états observés

- **Outils web :** capture native du bundle `74c25e7cfe5ccb2ea1a9e4ec97b59260a40a1fd24df9f801bc8ec578769703ac`, `1280 × 820`, à [agent-snapshots/ff59…png](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/ff59d7aa38f31f42fd7d05f169c575592418405c73ade8f8d859e9bc49a5439c.png). Elle montre le bouton **Démarrer ou vérifier /tools**, l’aide CDP, la carte et les deux textes repris ici. L’état correspond au service local non prêt.
- **HyperFrames Studio :** capture du même bundle, `1280 × 820`, à [agent-snapshots/e242…png](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/e242b8f22c6423695a6c5557ef4e1aa42c2c1e2ea63b72559094c63d3822136c.png). Le dock réduit la surface et rogne la composition, mais le badge et les textes de la carte sont visibles. La capture utilisateur [codex-clipboard-b780…png](C:/Users/kevin/AppData/Local/Temp/codex-clipboard-b780e529-87b8-4764-b25d-a5c7893e8f51.png) montre l’état plein écran; son build n’est pas identifié.
- **Navigateur :** capture native du même bundle à [agent-snapshots/07bd…png](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/07bdb3ffc2946b7bc338724b40f96a3f3df1fa3155eea71673256f7baa94a859.png). Elle vérifie le shell, la barre Flow et le rail, mais CEF y est encore en chargement et son contenu n’est pas capturé dans le framebuffer egui. La capture utilisateur [codex-clipboard-19e…png](C:/Users/kevin/AppData/Local/Temp/codex-clipboard-19e2245b-5183-4333-89a0-9076159b834c.png) confirme Google, `Personnel`, `Une minute pour commencer`, le favori **Track Content** et les libellés de page; son build n’est pas identifié.

Les captures live qualifient les états d’origine et leur code source. Elles ne qualifient pas visuellement le regroupement après compilation. Le mockup Navigateur utilise le shell et des pixels reconstruits à partir de la capture utilisateur. Les interactions du regroupement sont implémentées et compilent, mais aucune fenêtre post-build n’a encore été qualifiée.

## Sources de code contrôlées

- Le modèle de `WorkspaceTab` normalise Outils et HyperFrames vers `Screen::Browser` avec un `BrowserSurface` distinct dans [`app.rs`](../../../native/track-content-desktop/src/app.rs#L656); le rendu commun des trois surfaces passe par [`browser_workspace_screen`](../../../native/track-content-desktop/src/app/shell_ui.rs#L2743).
- Le sélecteur des surfaces est dans [`sites.rs`](../../../native/track-content-desktop/src/sites.rs#L3719) et le rail des onglets/surfaces dans [`browser_tab_rail.rs`](../../../native/track-content-desktop/src/sites/browser_tab_rail.rs#L103).
- Les règles CEF par surface et le cycle de vie sont dans [`webview_host.rs`](../../../native/track-content-desktop/src/webview_host.rs#L23), [`flow_browser/local_surface.rs`](../../../native/track-content-desktop/src/sites/flow_browser/local_surface.rs#L14), et les modules Outils/HyperFrames.

## Limite d’architecture à retenir

L’unification conserve des profils CEF distincts et des règles propres à chaque surface. Le bundle de diagnostic inclut le runtime CEF 154 protocole 6, mais n’a pas été activé dans le raccourci Windows et n’a pas été vérifié en fenêtre. Le lecteur du Studio de montage utilise toujours WebView2; cette livraison ne supprime donc pas WebView2 de toute l’application. La [spécification](./implementation-spec.md) décrit les contrats migrés et les limites qui restent à qualifier.
