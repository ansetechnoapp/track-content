# Reflow du dock droit et des surfaces embarquées — 28 octobre 2026

## Demande et périmètre

La capture utilisateur de 1274 × 821 pixels physiques montre le Studio de montage avec le panneau **PROJETS** ouvert à gauche, un centre noir réduit à environ 527 points et le dock **Outils web** à environ 488 points à droite : à cette largeur, le centre est la surface sacrifiée et le dock garde une largeur préférée.

Le travail sur le centre est documenté et implémenté ailleurs : plancher de 920 points pour le Studio, repli automatique de Projets sous `260 + 920 + 330 = 1510` points et reflow interne de l’éditeur (voir [responsive-1274x819/README.md](../global-project-panel-2026-10-28/responsive-1274x819/README.md), dans le dossier de la fiche Projets). Cette fiche couvre les trois pièces restantes du même problème :

1. la règle de négociation appliquée aux **autres** surfaces, qui protégeait encore le dock contre le centre ;
2. le comportement du **dock CEF lui-même** à sa largeur minimale ;
3. la **page `/tools` embarquée**, réellement rendue à la largeur du dock.

## Diagnostic et comparaison code / capture

- **Deux branches dans la négociation.** `native/track-content-desktop/src/layout.rs::effective` réservait au Studio un plancher de dock de 330 points (`(content − 920).max(330)`), mais calculait pour les autres surfaces un plancher central à 40 % du contenu. Résultat mesuré sur Workspace, navigation visible, viewport 1020 points : contenu 674 → centre 270 / dock 404. Le dock restait au-dessus de son propre plancher pendant que le centre passait sous le sien.
- **Le viewport CEF suit le dock.** `src/sites.rs:4257-4263` construit les bornes de l’enfant CEF depuis le rect du dock, amputé de la hauteur du pied d’erreur : la largeur de rendu de `/tools` est donc la largeur du dock en points egui. Réduire le dock réduit le viewport CSS de la page ; le shell web doit tenir à 330.
- **Le chrome natif du dock est déjà responsive.** `BROWSER_FLOW_TOOLBAR_STACK_BREAKPOINT = 422` (`src/sites.rs:423-427`) : en-tête sur une ligne de 66 points quand `main_rect.width() − 40 ≥ 422`, donc dock ≥ 462, sinon en-tête empilé de 96 points. À 330 et 360 points, l’en-tête empilé est le comportement attendu, pas un défaut.
- **Le bandeau `/tools` déborde à 330.** Mesure en headless Chrome sur la page réelle : à 330 px CSS, le conteneur de marque fait 100 px pour 109 px de texte (`clientWidth 100`, `scrollWidth 109`), soit 9 px de dépassement qui passe sous le bouton **Outils** dont le bord gauche est à 164 px. À 345 px, la marque tient (`109 = 109`). Avec `overflow: hidden; text-overflow: ellipsis` appliqué temporairement en page, `clientWidth` et `scrollWidth` valent tous les deux 100 : plus de recouvrement.
- **Capture de référence :** [capture-utilisateur-1274x821.png](capture-utilisateur-1274x821.png), SHA-256 `5679885b0c689c9a1bb68bb0fe005946838f96f21c482433bfec721d68278bcb`, 1274 × 821 pixels physiques, facteur DPI et identité de build non exposés. Elle atteste l’état dégradé, pas la règle appliquée depuis.

## Spécification — une seule négociation pour toutes les surfaces

Dans `effective()`, avec `content = viewport − rail − navigation − panneau Projets` (le panneau Projets est déjà retiré par `shell_ui.rs:744-756`) :

- `center_floor = min(surface_center_minimum, content)` — 920 points pour le Studio, 420 ailleurs ;
- `panel_floor = min(330, content)` ;
- si `content ≥ center_floor + panel_floor` → `max_right = min(content − center_floor, 840)` ;
- sinon → `max_right = min(panel_floor, content × 0.55)` ;
- largeur du dock = `min(largeur préférée, max_right)` ; l’état élargi continue de prendre tout le contenu.

Ordre de cession : le dock abandonne d’abord sa largeur préférée, puis tient son plancher de 330 points ; le centre ne passe sous son plancher qu’ensuite. Sous 600 points de contenu, les deux se partagent la surface (55 % maximum au dock) au lieu que le centre tombe à zéro.

### États chiffrés — Studio, dock droit, largeur préférée 500 points

| Viewport | Panneau Projets | Contenu | Centre | Dock |
|---|---|---|---|---|
| 1274 (capture) | replié automatiquement | 1274 | 920 | 354 |
| 1280 | replié automatiquement | 1280 | 920 | 360 |
| 1280 | rouvert manuellement | 1020 | 690 | 330 |
| 1350 | replié | 1350 | 920 | 430 |
| 1510 | ouvert | 1250 | 920 | 330 |
| 1680 | ouvert | 1420 | 920 | 500 |
| 300 (bout de course) | — | 300 | 120 | 180 (avant : centre 0 / dock 300) |

`effective()` donne alors dock 165 / centre 135, mais `app/work_panel_ui.rs:36-45` rend le dock à `max(180, …)` : la largeur réellement affichée est 180 et le centre conserve 120. Le plancher de 330 points du panneau ne s’applique plus sous ce seuil, volontairement : `minimum_width = min(330, max_width)`.

### États chiffrés — surfaces partagées, largeur préférée 500 points

| Surface | Viewport | Rail + navigation | Contenu | Centre / dock avant | Centre / dock après |
|---|---|---|---|---|---|
| Workspace | 1020 | 76 + 270 | 674 | 270 / 404 | 344 / 330 |
| Workspace | 980 | 76 + masquée | 904 | 420 / 484 | inchangé |
| Outils web | 950 | 0 | 950 | 450 / 500 | inchangé |

### Rendu natif mesuré — la règle appliquée dans un framebuffer egui

Trois captures `--gui-snapshot` (binaire `target/debug` reconstruit avec la feature `gui-diagnostics`, profil Desktop isolé sous TEMP, 1 pixel = 1 point egui). Le bord gauche du dock est lu en colonnes de pixels ; « règle précédente » est calculé depuis la branche non-Studio de `layout.rs` à HEAD, pas observé.

| Surface de diagnostic | Viewport | Rail + Projets | Contenu | Dock calculé | Dock mesuré | Règle précédente |
|---|---|---|---|---|---|---|
| Accueil, dock droit terminal | 1280 × 820 | 76 + 260 | 944 | 500 | 500 (bord à x = 780) | 500, identique |
| Accueil, dock droit terminal | 980 × 820 | 76 + 260 | 644 | 330 | 330 (bord à x = 651, centre 315) | 386, centre 258 |
| Sites, dock Navigateur | 1280 × 820 | 76 + 260 | 944 | 500 | 500 (bord à x = 780) | 500, identique |

Le deuxième cas est discriminant : à 644 points de contenu partagé, l’ancienne branche laissait 386 points au dock et 258 au centre ; la règle uniforme rend 330 et 315, et les cartes de la colonne centrale restent lisibles sans découpe. Les deux autres cas vérifient l’absence de régression là où les deux règles convergeaient.

| Capture | Image | SHA-256 |
|---|---|---|
| Accueil, dock terminal à 500 points | [work-panel-right-1280x820.png](live-snapshot-2026-10-28/work-panel-right-1280x820.png) | `5caf2811983682d0bfc1c1794eb8ae259c47eaf7d049e0b50cf4e5aebe2681c1` |
| Accueil, dock terminal cédé à 330 points | [work-panel-right-980x820.png](live-snapshot-2026-10-28/work-panel-right-980x820.png) | `518269825f8aa350c11c843beccfb822714bce76421b702c8470ab276c591d0e` |
| Sites, dock Navigateur à 500 points | [sites-browser-dock-1280x820.png](live-snapshot-2026-10-28/sites-browser-dock-1280x820.png) | `df02e05ffd8c61f82dca621778b45d3f83a3369984fe5d326742db46b0232b91` |

Limites de ces captures : ce sont des frames egui, donc la zone du dock Navigateur montre l’attente native « Ouverture de la page d’accueil » et non les pixels enfants CEF/WebView2 ; le profil isolé affiche « Aucun projet trouvé » et un avertissement de favoris Chromium, états de profil sans rapport avec la négociation. Le harnais écrit le PNG puis rend la main sur son délai et sort en code 2 avec « Aucune capture framebuffer native reçue dans le délai » ; les trois fichiers ont été vérifiés à 1280 × 820 et 980 × 820 pixels avant usage.

## Maquettes

Trois états rendus par [render-proposition.mjs](render-proposition.mjs) (Chrome headless, CDP `Page.captureScreenshot`, viewport largeur × 872 : 820 de fenêtre + 52 de bandeau d’annotation). La source de la marque `/tools` repliée est [proposition.html](proposition.html).

| État | Image | SHA-256 |
|---|---|---|
| 1280 × 820, Projets rouvert manuellement | [proposition-1280x820.png](proposition-1280x820.png) | `5eaa4308a6bf0ceffcedf6105ec73d904845984df0db5cca94e0a60a9aa833a4` |
| 1280 × 820, Projets replié | [proposition-1280x820-panneau-ferme.png](proposition-1280x820-panneau-ferme.png) | `cb96491472398da81338730bad2597c96466d88ce2da5d71d4f8b5fdf3ef6234` |
| 1510 × 820, les trois planchers satisfaits | [proposition-1510x820.png](proposition-1510x820.png) | `723c2c98a8cb31e2de9eff25501b672d9292a6892ee747c35623192e41e3b1cb` |

Ce qui est réel et ce qui est reconstruit :

- **Rendu réel** : [preuve-tools-330.png](preuve-tools-330.png), SHA-256 `1e2576cb975d81104e804c6acea6c4af46853d39427a93616988580766db5536`, et [preuve-tools-360.png](preuve-tools-360.png), SHA-256 `d83b1f110cab689e52a97e84df00357e2fbb975b1fce7e0db6d42674f2975fe3` — pages `/tools` réelles en headless à 330 et 360 px CSS.
- **Reconstruit** : le chrome Chromium (retour, recharge, omnibox, favori, avatar, ⋮, barre de favoris) et l’en-tête plum du dock, dessinés d’après la capture utilisateur et les constantes de `sites.rs`. À 330, un bandeau correctif par-dessus la capture montre la marque avec ellipse ; la capture sous-jacente conserve le dépassement mesuré. À 360, la capture réelle n’a pas besoin du bandeau (`109 = 109`), il est masqué.
- **Barre de titre et rangée blanche conformes au code courant** : bascule Projets en premier contrôle à la place du repère « e », groupe **Navigateur / Contexte actif / + / À droite / En bas** puis les commandes de fenêtre ; la rangée blanche ne garde que le sélecteur d’espace, le titre du projet et les onglets.
- **Omission documentée** : le code affiche le sous-titre de vue du Studio à partir de 780 points de centre (`COMPACT_HEADER_SUBTITLE_WIDTH`, `editing_studio_ui.rs:12`), donc aussi à 920. Les maquettes ne le montrent pas : le texte exact de la vue active dans cet état n’est qualifié par aucune capture de cette build. Cet écart est volontaire et n’affecte aucune mesure de largeur.

## Implémentation

- `native/track-content-desktop/src/layout.rs::effective` : les deux branches remplacées par la règle unique ci-dessus. Aucun seuil nouveau : `MIN_CENTER_WIDTH`, `MIN_EDITING_STUDIO_CENTER_WIDTH`, `MIN_PANEL_WIDTH`, `PROJECT_SIDEBAR_WIDTH`, `EDITING_STUDIO_COMPACT_THRESHOLD` et `MAX_RIGHT_PANEL_WIDTH` gardent leurs valeurs. Trois tests ajoutés : plancher du dock Studio à 1020 et 1250 points de contenu, plancher du dock préservé avant le centre à 674 points de contenu partagé, partage proportionnel à 300 points.
- `app/globals.css:4864-4865` : `overflow: hidden; text-overflow: ellipsis` sur `.studio-mobile-brand strong, small`, même motif que `.studio-mobile-context-button span:first-child`. La marque se replie au lieu de passer sous le bouton **Outils** quand le dock est à son plancher.

## Validation

Les deux exécutions cargo ont tourné sur les octets courants de `layout.rs` (dernière écriture 06:53).

- `cargo test --offline --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop layout::` : **15 passés, 0 échoué, 0 ignoré, 534 filtrés**, code de sortie 0.
- Suite complète du même binaire, sans filtre : **546 passés, 0 échoué, 3 ignorés** en 92,14 s, code de sortie 0.
- Les largeurs du tableau sont calculées depuis `effective()` ; les trois maquettes portent les mêmes nombres, vérifiés par le script de rendu (`projects`, `center`, `dock` mesurés dans la page rendue).
- `rustfmt --edition 2024 --check` sur `layout.rs` : code de sortie 0. `git diff --check` : code de sortie 0 (seulement des avertissements de normalisation CRLF sur des fichiers déjà en LF dans l’arbre de travail).
- `/tools` mesuré après le correctif CSS, headless Chrome sur le serveur de développement, règle reprise par `curl` dans `/app/globals.css` : à 330 px CSS la marque occupe 146 px (`clientWidth` 146 = `scrollWidth` 146, bord droit 158) et le bouton **Outils** commence à 164 → 6 px de dégagement, plus aucun recouvrement ; le `strong` rend `clientWidth` 100 pour `scrollWidth` 109 avec `text-overflow: ellipsis` appliqué, donc le texte est ellipsé et non coupé. À 360 px : marque 176/176, bord droit 188 contre 194, `strong` 109/109 — texte entier, l’ellipse n’est pas déclenchée. Le dépassement de 9 px documenté dans le diagnostic a disparu.
- `cargo build --offline --locked --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : terminé en 7 m 58 s, 53 avertissements, code de sortie 0, sur les mêmes octets.
- Trois captures natives `--gui-snapshot` avec profil Desktop isolé sous TEMP : les largeurs rendues mesurées dans les frames egui sont celles du tableau « Rendu natif mesuré », dont un cas où la nouvelle règle et l’ancienne divergent de 56 points (dock 330 rendu contre 386 calculé par la branche précédente).
- Non observé : les pixels enfants CEF/WebView2 dans ces frames, le Studio avec dock droit (aucune surface de diagnostic ne l’expose, et `app_state.rs` est sous écriture concurrente), et le rendu d’une fenêtre avec le registre réel des 12 projets.

## Revue et limites

- Rouvrir Projets à 1280 points laisse le centre à 690 points, sous son plancher de 920 : c’est le choix explicite de l’utilisateur, le dock étant alors exactement à son plancher de 330. Le repli automatique reste le comportement par défaut sous 1510.
- Une partie des largeurs est maintenant observée dans un rendu natif (tableau « Rendu natif mesuré », trois frames egui de cette build). Les lignes du tableau Studio restent des calculs de `effective()` corroborés par ces frames, pas des captures du Studio avec dock droit ; les snapshots egui n’incluent pas les pixels enfants CEF/WebView2.
- Le chrome Chromium du dock à 330 points est reconstruit ; sa tenue réelle (omnibox tronquée, boutons groupés) reste à observer.
- Le facteur DPI de la capture utilisateur est inconnu ; tous les seuils sont exprimés en points egui, jamais en pixels physiques.
- Reste à qualifier en live : Studio 1280 rouvert → 690 / 330 et 1510 → 920 / 330, le repli automatique sous 1510, et `/tools` à 330 dans le vrai dock avec son pied d’erreur scrollable. Aucune surface de diagnostic n’expose le Studio avec dock droit, et le harnais refuse une largeur inférieure à 980 points : le cas Workspace à 1020 avec navigation visible (344 / 330) n’est pas atteignable en capture sans ajouter une surface de fixture dans `app_state.rs`, ce que la règle d’un seul rédacteur par fichier interdit ici.
- Le reflow interne de l’éditeur et le repli automatique de Projets relèvent de la fiche sœur et n’ont pas été re-vérifiés ici.
