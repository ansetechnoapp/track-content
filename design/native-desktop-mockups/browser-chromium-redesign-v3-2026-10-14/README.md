# Navigateur Chromium — refonte V3 à valider

**État :** direction générale acceptée par l’utilisateur; le rendu des onglets a été resserré dans la [V4](../browser-chromium-redesign-v4-2026-10-14/README.md) à sa demande. Cette capture V3 sert désormais de comparaison avant/après. Aucun code d’application n’a été modifié.

![Proposition V3 : rail clair, onglet actif aubergine, barre Flow aubergine et Chromium encadré](proposition-visuelle-v3.png)

Le visuel est un prototype HTML/CSS rendu à 1280 × 820. La zone Chromium reprend le recadrage de la page réellement affichée dans la fenêtre. Je n’ai pas pu utiliser l’outil intégré ImageGen dans cette session; le mode CLI du skill exige une demande explicite distincte. Ce rendu déterministe garde donc les libellés et les proportions sous contrôle pour la validation.

## État réel analysé avant le dessin

La fenêtre a été relancée sur le build courant, sur `Screen::Browser`, avec le panneau partagé masqué. L’instance montre deux pages Google de la session **Personnel**; la première est active. Le rail réel affiche le sélecteur de session, un badge `P` sur chaque page et les commandes `…` / `×` sur la page active.

Le contenu de l’en-tête courant est **FLOW**, la cible **Une minute pour commencer**, les actions média désactivées, **Favoris** et le retour. Le pied de fenêtre porte deux avertissements et **Fermer**. La barre d’adresse, la barre de favoris **Track Content** et la page Web appartiennent au Chromium CEF intégré.

Captures de cette instance : [fenêtre live](baseline-current-onscreen.png), [zone Chromium live, sans chrome natif](baseline-current-browser-region.png), [framebuffer natif](baseline-current-native-frame.png). Le snapshot natif ne capture pas l’enfant CEF. La capture plein écran inclut la barre des tâches Windows au bas de l’image; le recadrage Chromium séparé fournit les pixels réels du navigateur sans cette superposition.

Le code confirme les limites de composition : rail par défaut de **176 px**, maximum de **220 px**, repli en rail compact à partir de **560 px** de largeur utile, et zone CEF d’au moins **250 px**. Les sous-titres des onglets sont montrés à partir de **160 px**. Les propriétaires principaux sont `src/sites.rs`, `src/sites/browser_tab_rail.rs`, `src/sites/browser_sessions.rs` et `src/app/workspace_screens_ui.rs`.

## Comparaison des propositions

| Point demandé | V1 générée | V2 générée | V3 proposée |
|---|---|---|---|
| Refonte de la composition | Même bandeau horizontal et même rail sous le bandeau; changement surtout de palette graphite/vert. | Déplace le titre dans un rail plein écran, mais garde un rail sombre classique et une grande action bleue « Nouvel onglet ». | Répartit clairement la fenêtre : rail clair de navigation, bande Flow aubergine réservée au contexte, Chromium dans une surface encadrée et pied d’alerte pleine largeur. |
| Onglets verticaux | Même position et même densité que l’écran réel. | Cartes plus grandes, mais rail dessiné à environ 244 px après normalisation à 1280, au-dessus de la limite de 220 px. | Rail de 220 px, compte et `+` discrets; onglet actif aubergine avec repère corail, titre, session/hôte et actions; onglet inactif calme. |
| État réellement disponible | N’intégrait pas les sessions, qui n’étaient pas encore présentes dans le code au moment de V1. | Omettait le sélecteur **Personnel** et le badge de session visibles dans le code et la capture actuels. | Reprend **Personnel**, les deux badges `P`, les deux pages Google et l’ordre réel. |
| Avertissement | Largeur fidèle, mais composition générale inchangée. | Le limite à la zone principale alors que le code l’étend à la fenêtre entière. | Deux messages et **Fermer** traversent toute la fenêtre. |
| Contenu Chromium | Rendu d’image approximatif. | Rendu d’image approximatif. | Recadrage d’une capture live de la zone Chromium actuelle; l’implémentation conserverait le rendu CEF. |

La critique de la V1 est donc fondée : elle recolorait surtout l’écran. La V2 avait une nouvelle géométrie, mais elle s’éloignait du code actuel sur la largeur du rail, les sessions et le pied d’alerte. La V3 corrige ces écarts et change aussi le contraste des surfaces et le cadrage de la page.

## Principes repris des navigateurs à onglets verticaux

- Firefox distingue le rail compact de la liste développée qui rend les titres lisibles et permet de masquer le rail pour récupérer de la place : [documentation Firefox](https://support.mozilla.org/en-US/kb/use-sidebar-access-tools-and-vertical-tabs).
- Vivaldi rend le rail redimensionnable et garde un état actif facile à repérer : [documentation Vivaldi — affichage des onglets](https://help.vivaldi.com/desktop/tabs/tab-display/).
- Edge décrit l’intérêt d’une liste latérale dont les titres peuvent rester visibles ou être réduits : [présentation officielle Edge](https://blogs.windows.com/msedgedev/2024/09/25/tame-your-workday-with-microsoft-edge-for-business/).

La maquette applique ces repères avec un rail titré, une largeur plafonnée conforme au code, un actif nettement distinct et un séparateur de redimensionnement. Elle n’ajoute ni groupes, ni épingles, ni recherche, ni favicons de site.

## Comportements à conserver si la direction est validée

| Contrôle | Comportement existant à conserver |
|---|---|
| Sélecteur **Personnel** | Ouvre la liste des sessions et garde les actions de création/renommage existantes. |
| `+` | Ouvre une nouvelle page d’accueil. |
| Ligne d’onglet | Active la page correspondante; sa sélection reste évidente. |
| `…` | Ouvre la page dans une autre session via le menu actuel. |
| `×` | Ferme la page active. |
| Séparateur du rail | Redimensionne le rail dans les bornes du code. |
| Chromium CEF | Garde la navigation, les favoris, l’adresse et le contenu Web. |
| Flow et pied de fenêtre | Gardent leurs libellés, leurs états désactivés, leurs deux avertissements et l’action **Fermer**. |

Le cadre extérieur et sa marge sont visuels; le contenu Web doit rester le contrôle rectangulaire natif CEF. La capture est statique et ne valide pas les états compact, sans onglet, les menus ouverts, le redimensionnement ou les clics.

## Fichiers

- [Prototype HTML/CSS](proposition-visuelle-v3.html)
- [Spécification de mise en page et d’interaction](implementation-spec.md)
- [Brief visuel](brief-visuel.txt)
- [V1 — proposition initiale insuffisante](../browser-chromium-redesign-2026-10-14/README.md)
- [V2 — proposition remplacée](../browser-chromium-redesign-v2-2026-10-14/README.md)
