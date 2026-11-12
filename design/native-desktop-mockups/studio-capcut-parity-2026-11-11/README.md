# Studio Track Content ↔ CapCut — audit et corrections du 11 novembre 2026

## Référence visuelle mesurée

La base est la capture CapCut fournie par l’utilisateur, 1919 × 1032, et le [crop de timeline conservé](../studio-capcut-timeline-2026-10-26/reference/capcut-timeline.png). L’inventaire complet des pixels, coordonnées, couleurs, zones et contrôles est dans [`studio-capcut-visual-2026-10-28/INVENTORY.md`](../studio-capcut-visual-2026-10-28/INVENTORY.md); les jetons d’interface sont dans [`TOKENS.md`](../studio-capcut-visual-2026-10-28/TOKENS.md).

Mesures principales :

| Zone | Mesure CapCut |
|---|---|
| Bande supérieure | y 0–35, `#141414` |
| Bande modules et en-têtes | y 36–76, `#303030` |
| Panneaux médias / aperçu / détails | x 9–656 / 664–1308 / 1316–1910 (647 / 645 / 595 px) |
| Barre d’outils de timeline | y 491–522, hauteur 32 px |
| Espace entre barre et règle | 102 px |
| Règle | y 626–649, hauteur 24 px |
| Gouttière de piste | largeur 123 px |
| Rangée de piste | environ 84 px |
| Barre de timeline | `#262626`; canvas et règle `#292929`; gouttière `#2A2A2A` |
| Texte, icône neutre, accent | `#E0E5E5`, `#C9C9C9`, `#00C1CD` |
| Playhead | trait 1 px `#939393` et poignée blanche distincte |
| Icônes de timeline | environ 16 px dans une cible estimée à 28 × 28 px |

La capture donne la forme visuelle, pas les hitboxes ou les états d’interaction. La taille de cible reste une estimation. Les guides CapCut documentent l’ordre médias → aperçu → timeline et propriétés à droite, Split, Delete left/right, Add marker, Track Magnet, Auto Snapping, navigation image par image et zoom par `Shift + Scroll`. Ils ne fixent pas les pixels des icônes ni les breakpoints responsive. Voir le [guide Desktop](https://www.capcut.com/resource/how-to-use-capcut-on-pc), le [guide des outils d’édition](https://www.capcut.com/resource/how-to-use-capcut), le [guide PC qui cite Track Magnet et Auto Snapping](https://www.capcut.com/resource/pc-professional-video-editor), le [guide des superpositions](https://www.capcut.com/resource/free-video-overlay-effects) et les [changements d’interface](https://www.capcut.com/help/capcut-ui-update-changes).

### Gouttière de pistes — écart mesuré à conserver pour l’instant

CapCut mesure 123 px dans la capture de référence. Track Content réserve 148 à 170 points (`timeline_time_scale`), car il place les commandes de verrouillage, visibilité, son et menu, puis le nom de piste à partir de `rect.left() + 104`. Réduire mécaniquement la gouttière à 123 laisserait 15 points au nom avant la règle et tronquerait presque toutes les identités de piste. La différence reste visible (25 à 47 points), mais préserver noms et commandes accessibles prime jusqu’à une maquette qui résout ce conflit sans rétrécir les cibles ni masquer l’identité des pistes.

## Observation live de CapCut — 12 novembre 2026

Le `ProductInfo.xml` local indique CapCut `9.7.0.4153`. Une capture en lecture seule de sa fenêtre à 1280 × 720 a fourni le [crop timeline et outils](live-capcut-9.7-timeline.png), 1280 × 356; il exclut le titre du projet et le panneau de détails. Il montre la disposition compacte réelle, les pistes et les icônes depuis **+** jusqu’au zoom. La capture confirme les états visibles à cet instant, pas leurs actions. Aucun menu n’a été ouvert et aucun média ou montage n’a été modifié. L’identité de build de la capture utilisateur d’origine (1919 × 1032) reste inconnue.

## Corrections livrées

- Palette Studio neutre mesurée, en-têtes continus, lecteur noir, contrôle d’agrandissement distinct du plein écran, timecode complet lorsque le transport a assez de place.
- Transport Track Content : timecode à gauche, Image précédente / Lecture / Image suivante / Arrêt, curseur de lecture et plein écran. La capture CapCut fixe montre le timecode, Lecture, puis les réglages d’aperçu/ratio; elle représente un projet vide alors que les captures diagnostiques Track Content ont un montage actif. La différence des commandes de transport reste à comparer dans un état CapCut avec médias.
- Playhead uniforme dans Timeline, Montage vidéo et Texte & audio : trait gris d’un pixel aligné à la grille et poignée blanche séparée.
- Barre timeline : icônes de 16 px, cibles estimées à 28 × 28 px, icônes neutres `#C9C9C9`, accents actifs `#00C1CD`; les outils actifs utilisent le fond neutre mesuré `#1B1B1C`. Le crop confirme le « + » clair à point cyan, le pointeur avec chevron, les séparateurs après « + » et le pointeur, puis Undo, Redo, Split, Delete left/right, Supprimer et Marker sans séparateur avant Split. Le ripple global Track Content vient ensuite. L’image fixe confirme la géométrie; elle ne révèle pas les choix du menu du pointeur ni les réactions au survol/clic.
- Le menu « + » rassemble l’insertion de médias/texte/audio et l’ajout de piste/calque; le libellé autonome « Piste » disparaît de la barre. « Sélection de passages » reste un contrôle de partage propre à Track Content, sous forme d’icône 28 × 28 px avec nom accessible et infobulle.
- Les boutons image précédente/suivante et le champ de secondes ont quitté la barre de timeline : le lecteur fournit déjà cette navigation et son timecode. La barre retrouve ainsi l’espace libre de la référence après Marker.
- Commandes séparées : **Aimant du montage principal** et **Auto Snapping** ont leurs propres états et démarrent activés comme dans la capture. L’effet Track Content — raccord après suppression sur la première piste seulement — est une interprétation à valider dans CapCut; la doc confirme deux outils distincts, sans fixer ce périmètre. Auto Snapping aligne déplacements et trims aux bords de clips et au curseur.
- Timeline dédiée à environ 52 % de la hauteur utile; Montage vidéo large à environ 56 %, plafond de 540 px, rangées plafonnées à 84 px et espace libre sous les pistes quand le viewport est large.
- Dock global Projets replié à la première entrée dans le Studio, quelle que soit la largeur, pour réserver l’espace aux médias; son bouton global permet de le rouvrir. Si on le rouvre puis réduit la fenêtre, les seuils responsive le replient sous 1180 px sans dock droit ou 1510 px avec dock de travail à droite.
- Largeurs par défaut des colonnes sur grand viewport : Médias 34 %, Inspecteur 31 %, aperçu dans l’espace restant. À 1920 px, les captures donnent environ 642 / 654 / 587 px, proches des 647 / 645 / 595 px de CapCut. Les panneaux restent redimensionnables.
- Sous 1180 px, Montage vidéo et Timeline passent à des onglets de panneaux compacts; Aperçu est sélectionné par défaut et la timeline reste visible.
- Le navigateur horizontal est caché quand toute la durée tient à l’écran et réapparaît après zoom.

La barre conserve les outils Track Content qui n’ont pas d’équivalent CapCut dans les sources étudiées : liaison manuelle, assemblage A/B, partage, pas d’image et ripple global explicite. **Supprimer la partie gauche/droite** coupe au playhead puis conserve une seule étape d’annulation. L’effet Track Content attribué à Track Magnet — raccorder la première piste et laisser les autres à leur temps — est une hypothèse à valider dans CapCut. Sans l’aimant principal, les autres clips restent en place. Les séquences narratives gardent leur règle de contiguïté propre au modèle. **Ajouter un marqueur** persiste un repère au playhead; le clic droit sur la règle ajoute un repère à cet endroit ou supprime celui visé. Les marqueurs se dessinent dans la règle et sur les pistes.

## Proposition pré-code — zoom de timeline par Maj + molette

Le guide CapCut Desktop documente `Shift + Scroll` pour zoomer la timeline. Le code Track Content réserve actuellement le zoom à `Ctrl + molette`; la molette simple fait défiler la vue temporelle. La proposition [annotée sur la capture post-build actuelle](interaction-mockup-shift-scroll.png) montre le geste au point sous le pointeur. Elle ne change aucun contrôle visible : la modification porte sur la reconnaissance de Maj + molette et conserve Ctrl + molette comme raccourci.

Portée : **Montage vidéo**, **Timeline**, **Texte & audio** et **Audio**. Le code accepte maintenant Maj + molette et garde Ctrl + molette; les timelines de composition et l’atelier Audio maintiennent le temps sous le pointeur. Un delta horizontal seul fonctionne aussi avec Maj ou Ctrl.

## Reflow de l’en-tête Montage vidéo — 12 novembre

La capture baseline de 1280 × 720 montrait la visibilité des vues du Studio chevauchant l’état **Enregistré**. La [maquette pré-code et son relevé](header-reflow-2026-11-12/README.md) gardent le projet et la navigation dans la première rangée, puis le nom du montage, **Enregistrer**, son état et les commandes d’export dans la seconde. Le code choisit le bandeau explicite lorsque `ui.available_width() < 1440.0`; au-dessus, le layout fluide peut s’enrouler si la largeur réelle ne suffit pas.

Le build diagnostique partagé est passé avec l’unique avertissement `unused_mut` préexistant dans `src/app/script_ui.rs:3176`; SHA-256 de l’exécutable `2F45F1BF7EADC87927B76F5623508970510E06DB614D3FD8422931D95CFE47C1`. Les huit captures utilisent la fixture synthétique `missing-media`; leurs manifestes indiquent `fixtureRevisionUnchanged: true`, `actionParityTested: false` et `releasePackageTested: false`.

| Viewport logique | Capture post-build | Observation du bandeau |
|---|---|---|
| 1280 × 720 | [PNG](header-reflow-2026-11-12/post-build-reflow/1280x720/editing-studio-montage-video.png) | Deux rangées; aucune superposition. |
| 1439 × 900 | [PNG](header-reflow-2026-11-12/post-build-reflow/1439x900/editing-studio-montage-video.png) | Layout compact deux rangées. |
| 1439 × 900, titre long | [PNG](header-reflow-2026-11-12/post-build-reflow/1439x900-long-project-title/editing-studio-montage-video.png) | Deux rangées; titre tronqué, commandes accessibles. |
| 1440 × 900 | [PNG](header-reflow-2026-11-12/post-build-reflow/1440x900/editing-studio-montage-video.png) | Deux rangées, sans chevauchement; la branche effective n’est pas enregistrée. |
| 1463 × 900 | [PNG](header-reflow-2026-11-12/post-build-reflow/1463x900/editing-studio-montage-video.png) | Une rangée, sans chevauchement. |
| 1464 × 900 | [PNG](header-reflow-2026-11-12/post-build-reflow/1464x900/editing-studio-montage-video.png) | Une rangée, sans chevauchement. |
| 1600 × 1000 | [PNG](header-reflow-2026-11-12/post-build-reflow/1600x1000/editing-studio-montage-video.png) | Rangée unique sans chevauchement. |
| 1920 × 1028 | [PNG](header-reflow-2026-11-12/post-build-reflow/1920x1028/editing-studio-montage-video.png) | Rangée unique conservée. |

Les captures ont été inspectées visuellement. La bascule est bracketée entre les viewports demandés 1440 et 1463 points; le harnais n’exporte ni `ui.available_width()` ni `pixels_per_point`, donc la largeur exacte de transition n’est pas mesurée. Elles ne valident pas les clics, la navigation clavier, le rendu média WebView2 ni le paquet Release. Le manifeste laisse `visualInspectionComplete: false`, car le harnais ne consigne pas une inspection manuelle.


## Captures post-build

Le bundle diagnostique initial `85339a61904a5dd331128e14427a9e6325f88c2a9d007c8ca19eef19e5236cd2` (SHA-256 `4a8da67ab5a839c0bf60d373f09a06724dec96af607b98c547ccc03e5039091a`) a produit les cinq captures historiques ci-dessous. Elles précèdent Delete left/right et Add marker.

Les captures ci-dessous ont été inspectées visuellement après le build :

- [Montage vidéo — 1920 × 1028](post-build/montage-wide-transport/editing-studio-montage-video.png)
- [Timeline — 1920 × 1028](post-build/timeline-wide-transport/editing-studio-timeline.png)
- [Texte & audio — 1920 × 1028](post-build/text-audio-wide-transport/editing-studio-text-audio.png)
- [Montage vidéo — 980 × 780](post-build/montage-compact-transport/editing-studio-montage-video.png)
- [Timeline — 980 × 780](post-build/timeline-compact-transport/editing-studio-timeline.png)

Un second build diagnostique, bundle `7cbc5c727fdf091324fae4779caa1e534ad21c98e62e171e5b9f02153c447533`, SHA-256 de l’exécutable `fa8aae1c0178e0791592c74886338e6d626c7a83dfb6d93c8382d98b09a253f9`, inclut ces commandes et les états séparés **Aimant du montage principal / Auto Snapping / Linkage**. Il n’a pas été activé dans la fenêtre utilisateur.

- [Montage vidéo final — 1920 × 1028](post-build/capcut-parity-final-2026-11-11/editing-studio-montage-video.png)

La capture du bundle `7cbc5c…` a été inspectée visuellement : les actions de coupe et de marqueur ainsi que les commandes **Aimant du montage principal / Auto Snapping / Linkage** sont visibles. Elle précédait le regroupement de l’ajout de piste dans « + » et l’iconification de « Sélection de passages ».

Le build de diagnostic isolé a produit l’exécutable SHA-256 `268878a1313d76f67daf016cab64bf664a609ab29150af4238a99d63f8eccb21`. Il utilise une copie du workspace et un shim temporaire de visibilité limité aux deux types Gemini TTS, seulement pour contourner le refactor concurrent pendant la compilation. Les sources TTS du workspace principal n’ont pas été touchées par cette correction CapCut. Le `cargo check` du workspace principal reste bloqué par ces erreurs de visibilité.

Les captures post-build après alignement de la barre ont été inspectées visuellement :

- [Montage vidéo — 1920 × 1028](post-build/toolbar-capcut-aligned-wide-2026-11-11/editing-studio-montage-video.png)
- [Montage vidéo compact — 980 × 780](post-build/toolbar-capcut-aligned-compact-2026-11-11/editing-studio-montage-video.png)

La barre garde une seule ligne aux deux tailles. Le menu « + », le pointeur avec chevron, les séparateurs, Marker, le ripple propre à Track Content et le groupe Aimant/Auto Snapping/Linkage sont visibles; les pas d’image et le champ de secondes en doublon ont été retirés de la timeline, tandis que la navigation reste sous le lecteur. Chaque manifeste confirme `fixtureRevisionUnchanged: true`; il indique `actionParityTested: false`, `releasePackageTested: false` et `visualInspectionComplete: false` (le harnais ne met pas ce dernier champ à jour après inspection manuelle).

Chaque manifeste confirme `fixtureRevisionUnchanged: true`. Le manifeste final indique `actionParityTested: false` et `releasePackageTested: false`.

Les captures utilisent une fixture synthétique dont les fichiers vidéo et image sont manquants. Le lecteur noir est son fond egui : le framebuffer ne contient pas les pixels du média WebView2 et ne prouve pas la lecture vidéo.

### Geste Maj + molette — build courant du 11 novembre

Le `cargo check --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe dans le workspace partagé. Le build `cargo build --locked --offline --jobs 1 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe en 7 min 05 s; SHA-256 de l’exécutable `ECAE080E11CD907206AA7E23AF2221A3B67525DA8B9FEA4AFF4E7EE67E02C7EB`. Il émet un avertissement `unused_mut` déjà présent dans `src/app/script_ui.rs:3176`.

- [Montage vidéo — 1920 × 1028](post-build-shift-scroll-wide/editing-studio-montage-video.png), SHA-256 `C86F3132315E235910EC7A1A53126B586DB51FB9EF12F71FE296EB629023D433`.
- [Montage vidéo — 980 × 780](post-build-shift-scroll-compact/editing-studio-montage-video.png), SHA-256 `793FA9A61042100738BB1C00564C42DD2632C26B7AE82061C307F83245793ECA`.

Les deux captures proviennent du même binaire et de la fixture synthétique `missing-media`; elles ont été inspectées visuellement. La barre reste sur une ligne, les groupes ne se chevauchent pas et les panneaux restent lisibles. Les manifestes confirment `fixtureRevisionUnchanged: true`, `actionParityTested: false`, `releasePackageTested: false` et `visualInspectionComplete: false` (le harnais ne met pas ce dernier indicateur à jour après l’inspection manuelle). Aucun test automatisé n’a été lancé. La modification n’ajoute pas de contrôle visuel, donc l’annotation pré-code ci-dessus montre le geste proposé; ni le framebuffer ni la capture ne valident l’interaction à la molette.

La capture live CapCut 9.7.0.4153 à 1280 × 720 est limitée au crop timeline lié plus haut; aucune disposition complète de la fenêtre à cette taille n’est conservée. La version de la capture utilisateur 1919 × 1032 reste inconnue et les actions de menu ne sont pas observées.

## Écarts qui restent à traiter

- La gouttière de piste reste plus large que CapCut (148–170 contre 123 mesurés). Le rétrécissement direct ne laisse que 15 points à l’étiquette actuelle et détruit la lisibilité des noms personnalisés; concevoir d’abord une disposition compacte qui préserve les noms et les actions.
- Le crop fixe la forme visible et les séparateurs des icônes principales, mais pas leurs tracés vectoriels source, les états au survol/clic, les choix du menu du pointeur/Linkage ou la disposition compacte de CapCut. Les glyphes Track Content sont des tracés egui rapprochés à partir des pixels, pas les ressources internes CapCut.
- Le chevron dessiné avec Pointeur est visuel seulement : le bouton garde l’action Sélection et annule une liaison en attente; aucun menu ne s’ouvre. Le bouton Linkage Track Content, lui, n’a pas encore le chevron visible dans la capture CapCut. Leurs menus et actions exacts ne sont pas inventés sans état interactif de référence.
- Les sources CapCut trouvées ne précisent pas le ripple exact de Delete left/right entre pistes, ni l’interaction de Track Magnet avec liaison, séquences ou pistes verrouillées. Limiter l’effet Track Content à la première piste est une hypothèse d’implémentation, pas un comportement CapCut confirmé; une session interactive reste nécessaire.
- L’Inspecteur dépend de Track Content et n’est pas encore vérifié action par action face aux propriétés contextuelles CapCut. Les modules CapCut sans fonction Track Content correspondante ne doivent pas apparaître comme de faux onglets.
- Les captures ne valident pas les actions de transport, le drag de trim, les nouveaux clics de marqueur/retrait gauche/droite, la lecture réelle WebView2, les DPI ou le paquet Release. La barre de transport CapCut doit être observée dans un montage actif avant de retirer ou déplacer des commandes dont l’absence n’est visible que dans le projet vide fourni.

## Maquette

`node design/native-desktop-mockups/studio-capcut-parity-2026-11-11/render-mockup.mjs` conserve les propositions déterministes antérieures. Les images dans `mockup/` sont historiques : elles précèdent le dock Projets replié, le regroupement « + » et le retrait des commandes dupliquées de la timeline. Ne pas les prendre pour le rendu final. Les captures post-build ci-dessus montrent le code courant et servent à la revue visuelle.
