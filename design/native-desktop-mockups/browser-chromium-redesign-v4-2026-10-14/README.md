# Navigateur Chromium — onglets compacts V4

**État :** l’utilisateur a demandé l’implémentation de l’écran Navigateur montré dans sa capture. Cette demande valide la densité V4 : la ligne compacte, son icône de 21 px, le badge réduit et l’actif aubergine marqué corail sont présents dans `src/sites.rs` et `src/sites/browser_tab_rail.rs`.

![Proposition V4 avec onglets verticaux compacts](proposition-visuelle-v4.png)

## Changement demandé

Dans l’image jointe, la zone encadrée rouge était occupée par deux cartes de 62 px, avec des marges généreuses, une icône de 29 px et la répétition de **Personnel** dans chaque sous-titre. La session étant déjà choisie dans le sélecteur au-dessus, cette répétition alourdissait la liste.

La V4 réduit une ligne à **38 px** et l’icône à **21 px**. Les deux lignes avec leur espacement prennent environ **78 px** en hauteur, contre **131 px** dans la V3 : environ **40 % de moins**. La première page garde un fond aubergine, un fin repère corail, le menu `…` et `×`; la seconde reste une ligne simple. Le titre **Google** est plus lisible que le sous-titre minuscule de la première variante. Le badge `P` et le sélecteur **Personnel** préservent la session; l’adresse n’est plus répétée dans la ligne.

La sélection ressort donc par sa forme et son contraste, sans encadrer chaque page dans une grande carte. Les actions restent groupées sur l’onglet actif comme dans l’écran observé.

## Avant et après

| V3 | V4 compacte |
|---|---|
| [Prototype initial accepté pour la direction](../browser-chromium-redesign-v3-2026-10-14/proposition-visuelle-v3.png) | [Onglets compacts proposés](proposition-visuelle-v4.png) |

La [capture live complète d’origine](../browser-chromium-redesign-v3-2026-10-14/baseline-current-onscreen.png) et le [recadrage Chromium réel](../browser-chromium-redesign-v3-2026-10-14/baseline-current-browser-region.png) restent disponibles pour le contexte.

## Maquette et implémentation native

Le PNG reste un prototype HTML/CSS à 1280 × 820, utilisant les pixels Chromium de la capture réelle. L’écran équivalent est implémenté en egui natif dans `src/sites.rs` et `src/sites/browser_tab_rail.rs`; le navigateur reste une fenêtre enfant CEF existante. Le rail plein écran mesure 220 px, tandis que le rail du navigateur docké garde son défaut de 176 px. Le menu de session et la visibilité du viewport font l’objet d’une correction distincte décrite dans [la revue du menu de session](../browser-session-menu-visible-2026-10-14/README.md).

Fichiers : [prototype HTML](proposition-visuelle-v4.html), [spécification](implementation-spec.md), [brief](brief-visuel.txt). La cible Flow, les actions désactivées et le pied d’avertissement ont été conservés. Le profil CEF de validation contenait trois pages au redémarrage; la capture post-build montre deux pages **Favoris** et la page Google active. Le contenu de ce profil n’est pas généré par la maquette.

## Vérification post-build — 14 octobre 2026

Le build diagnostic versionné `b94dbab024e008449225adc6b778193af2edab741acde353b8b2598cfd0c68dc` a été lancé dans l’application et laissé sur l’écran **Navigateur**. La capture [egui](post-build-egui-b94d.png) montre les surfaces natives; le framebuffer egui ne contient pas les pixels de la fenêtre enfant CEF. La capture CDP séparée [Google actif](post-build-cef-active-b94d.png) montre le contenu de la page.

`browser cdp` confirme `embedding.verified: true`, `placement_verified: true` et `visible: true`. Le rectangle demandé et mesuré est `(x=233, y=77, 1034 × 681 px)` dans le client de 1280 × 820 px; la page Chromium reste dans son HWND natif. Aucune suite de tests n’a été lancée.
