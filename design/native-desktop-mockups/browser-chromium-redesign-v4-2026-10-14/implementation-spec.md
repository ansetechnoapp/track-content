# Spécification — densité compacte des onglets

## État

L’utilisateur a demandé l’implémentation de l’interface Navigateur de sa capture du 14 octobre 2026, ce qui valide cette densité compacte. `src/sites.rs` configure les surfaces de l’écran et `src/sites/browser_tab_rail.rs` dessine les lignes compactes et leurs actions. Le rail du plein écran utilise 220 px fixes; le rail docké conserve sa largeur initiale de 176 px et son redimensionnement. Le viewport CEF garde son cycle natif de synchronisation. La correction de superposition du sélecteur est documentée dans [la revue du menu de session](../browser-session-menu-visible-2026-10-14/README.md).

## Mesures de la maquette

| Élément | V3 | V4 |
|---|---:|---:|
| Hauteur d’une ligne | 62 px | 38 px |
| Icône générique | 29 × 29 px | 21 × 21 px |
| Badge de session | 13 × 13 px | 10 × 10 px |
| Écart entre les deux pages | 7 px | 2 px |
| Hauteur totale des deux lignes | 131 px | 78 px |

## Règles de présentation

- **Session** reste choisie dans le contrôle en haut du rail; ne pas réimprimer le nom de session sous le titre de chaque page.
- Garder le petit badge `P` sur les deux lignes pour leur session, et l’icône générique réellement disponible.
- Afficher le titre de page sur une seule ligne, aligné au centre de l’icône. L’URL peut rester dans l’info-bulle existante et n’occupe pas la place du titre.
- Présenter la sélection par un fond aubergine, un repère corail de 3 px et une ombre discrète. Réduire le rayon de carte à 7 px.
- Garder l’onglet inactif sans carte persistante; son nom et son icône restent présents. Prévoir un retour de survol discret à l’implémentation.
- Afficher `…` et `×` seulement sur la ligne sélectionnée, comme dans l’écran actuel.
- Ne pas modifier le sélecteur, le compte, `+`, les commandes de session ni la page Chromium.

Cette proposition montre deux onglets Google dans la session **Personnel**. Quand des pages de même titre doivent être différenciées, l’info-bulle de la ligne conserve l’URL et la session complète; la maquette statique ne crée pas d’identifiant artificiel.

## Validation native

Le build diagnostic versionné `b94dbab024e008449225adc6b778193af2edab741acde353b8b2598cfd0c68dc` charge cette composition dans le logiciel. Les captures egui et CDP sont séparées, car le framebuffer natif ne capture pas les pixels CEF. Le diagnostic `browser cdp` mesure la vue enfant visible et vérifie les bornes demandées `(233, 77, 1034 × 681 px)` dans le client `1280 × 820 px`. Voir les deux fichiers post-build dans le [journal V4](README.md).
