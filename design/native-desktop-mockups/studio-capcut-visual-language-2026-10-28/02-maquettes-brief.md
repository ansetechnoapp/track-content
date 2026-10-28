# Gate 2 — Maquettes et brief

Écran : **Studio de montage** (`src/app/editing_studio_*`). Objectif : recentrer le visuel sur le langage CapCut sans changer le comportement.
Date : 28 octobre 2026. Build source : worktree `2026-10-26_00-25`, commit `cd87b507`.
Document précédent : [01-inventaire-code-capture.md](01-inventaire-code-capture.md) (Gate 1, fermé).

## 1. Les trois images

| Fichier | Ce que c'est | Preuve |
|---|---|---|
| [mockup/02-maquette-A-timeline-1920x1032.png](mockup/02-maquette-A-timeline-1920x1032.png) | Vue **Timeline**, clip `snaptik_7688080020069240086_v3.mp4` sélectionné, curseur 6,067 s, Inspecteur ouvert sur le bloc ANIMATION | transformation colorimétrique déterministe de [baseline/05-timeline-inspector-open-1920x1032.png](baseline/05-timeline-inspector-open-1920x1032.png), capture réelle du binaire |
| [mockup/03-maquette-B-texte-audio-1920x1032.png](mockup/03-maquette-B-texte-audio-1920x1032.png) | Vue **Texte & audio**, SCRIPT SOURCE vide, PARTITION TEMPORELLE à 7 rangées, INSPECTEUR à 4 sections repliées | même transformation sur [baseline/02-texte-audio-1920x1032.png](baseline/02-texte-audio-1920x1032.png) |
| [mockup/04-maquette-C-typographie-1920x1032.png](mockup/04-maquette-C-typographie-1920x1032.png) | Spécimen typographique 2× : rendu **actuel** (Ubuntu-Light + Hack, les polices réellement embarquées par egui 0.33) contre rendu **proposé**, sur la même grille et les mêmes jetons, plus une bande de poids | composité PIL, chaînes recopiées à l'identique depuis les captures |

**Statut : proposition de design, pas une preuve de fonctionnement.** Aucune des trois n'est une capture d'un build. Elles ne montrent que ce qui est déjà rendu par le binaire actuel, dans une autre palette (A, B) ou une autre police (C).

### 1.1 Pourquoi A et B sont des remaps et non des redraws

Une maquette redessinée à la main peut inventer ou oublier un contrôle. Celles-ci partent de la capture réelle : chaque pixel de la zone Studio est remplacé par la cible du rôle que sa couleur occupe, le shell (y < 78) étant copié sans modification. Les libellés, positions, valeurs et états sont donc ceux du binaire, par construction.

Ce que ce procédé **ne peut pas** rendre, et qui est traité ailleurs :

- la **typographie** → maquette C ;
- les **radii, marges et hauteurs** → non changés, voir §3.2 ;
- les **contrôles CapCut absents chez nous** → §6, signalés et non créés.

### 1.2 Reproductibilité

Générateurs : `lut.py` (table source→cible + remap) et `typo.py` (spécimen), écrits dans le dossier de session temporaire, **hors dépôt**. La table complète est recopiée en §2 de ce document, qui suffit à régénérer les images. Le script `agent-control.mjs` du dépôt a servi aux captures du Gate 1 uniquement.

À trancher (voir §8) : faut-il versionner ces deux scripts dans `design/native-desktop-mockups/studio-capcut-visual-language-2026-10-28/mockup/` pour que la Gate 5 puisse re-soumettre les mêmes images.

## 2. Jetons appliqués dans les maquettes A et B

Colonne *statut* : **M** = mesuré sur la référence CapCut 1919 × 542 (zone indiquée au Gate 1 §4) ; **C** = calculé ; **H** = hypothèse assumée, la référence ne fournit pas d'équivalent.

| Rôle | Source mesurée (capture courante) | Cible | ΔL\* | ΔY | Statut | Où ça s'applique |
|---|---|---|---|---|---|---|
| fond application | `#0E1416` | `#141414` | +0,4 | +7 % | M | gouttière, fond sous les panneaux |
| fond de panneau | `#192325` | `#262626` | +2,3 | +26 % | M | intérieur des `Frame`, barre d'outils, règle |
| anneau de `Frame` | `#141D1F` | `#1E1E1E` | +1,3 | +15 % | M | `Frame::fill` des panneaux |
| couloir de piste | `#282828` / `#2B2B2B` | `#292929` | +0,5 / −0,9 | +4,5 % / −8 % | M | `TIMELINE_ROW` et `TIMELINE_ROW_ALT` **confondues** |
| en-tête de piste | `#232323` | `#2A2A2A` | +3,3 | +38 % | M | colonne de gauche + règle |
| rail de sélection | `#2F3839` | `#323232` | −2,0 | −14 % | M | ligne de piste sélectionnée |
| corps de clip | `#303F41` | `#004D52` | +3,7 | +30 % | M | `TIMELINE_CLIP_FILL` |
| bandeau de clip | `#008492` | `#1A5F64` | −13,6 | −50 % | M | en-tête du clip, `editing_studio_composition_ui.rs:2229` |
| étiquette de clip | — | `#E8FCFE` | — | — | M | texte sur bandeau |
| bordure de `Frame` | `#364546` | `#1E1E1E` | **−16,8** | **−76 %** | M | `Frame::stroke` → **le changement de chrome principal** |
| séparation de couloir | `#3D3D3D` | `#262626` sur 2 px | — | — | M | entre les raies |
| puce / bouton | `#3C3C3C` | `#3B3B3B` | −0,4 | −3 % | M | `widgets.inactive.bg_fill` (valeur implicite egui rendue explicite) |
| actif / sélection | `#1B4B40` | `#1B1B1C` | **−18,7** | **−81 %** | M | `selection.bg_fill`, `widgets.active.bg_fill` |
| survol | `#233433` | `#323232` | — | — | **H** | le survol CapCut n'est pas mesurable sur une capture statique |
| grille | `#393939` | `#494949` | +7,1 | +63 % | M | `TIMELINE_GRID`, graduations de règle |
| texte primaire | `#E6E6E6` | `#F5F5F5` | +5,2 | +15 % | M | labels, valeurs |
| texte secondaire | `#8C8C8C` | `#A6A6A6` | +9,9 | +45 % | **C** | timecodes de règle, sous-titres de section |
| encre d'icône | `#9A9A9A` | `#B1B1B1` | — | — | M | glyphe d'en-tête de piste, barre d'outils |
| curseur de lecture | `#F5F5F5` | `#FFFFFF` | — | — | M | 2 px, poignée |
| accent | `#109C80` `#00B6C3` `#00BECA` `#0DA68F` | `#00C1CD` | +13,7 | +67 % | M | les quatre accents concurrents **unifiés en un seul** |
| clip texte (vert) | `#1F5B44` / `#14694D` | `#1A5F64` / `#004D52` | — | — | **H** | la référence n'a pas d'équivalent vert ; voir §5 |
| lettrebox vidéo | `#0A0F11` | `#0A0A0A` | −0,3 | −5 % | **H** | seul traitement possible : retirer la teinte ; la capture CapCut ne montre pas de lettrebox |
| ascenseur | `#676767` | `#6C6C6C` | +0,4 | +6 % | **H** | `#6C6C6C` est mesuré comme texte de règle CapCut, réutilisé ici pour l'ascenseur |
| rouge d'enregistrement | `#DA4948` | `#E65E5E` | +2,1 | +21 % | **C** | aligné sur le rouge déjà rendu par la capture courante ; n'est pas un jeton CapCut |

Deux valeurs de la référence sont **explicitement refusées** : `#6C6C6C` comme texte secondaire (2,88:1 sur `#262626`, échoue WCAG 1.4.3 sur du texte) et `#B1B1B1` comme texte (réservé à l'encre d'icône). `#A6A6A6` est le gris le plus sombre passant 4,5:1 sur les six fonds neutres retenus.

## 3. Deltas mesurés entre la capture et la maquette

### 3.1 Structure

| Contrôle | Maquette A | Maquette B |
|---|---|---|
| dimensions | 1920 × 1032 identiques | 1920 × 1032 identiques |
| shell y < 78 | identique au bit près | identique au bit près |
| mapping couleur→couleur dans la zone Studio (y ≥ 78) | **fonction stricte** : 4 014 couleurs sources, 4 014 paires source→cible | **fonction stricte** : 3 095 / 3 095 |
| pixels de la zone Studio inchangés | 144 525 (7,89 %) | 431 (0,02 %) |

Le mapping étant une fonction de la seule couleur, et non de la position, **aucun libellé, contrôle, valeur ou état n'a pu être ajouté, retiré ou déplacé**. Les 7,89 % de pixels inchangés de la maquette A sont les couleurs déjà conformes (`#262626`, `#3B3B3B`) et les rails rouges sémantiques des pistes.

### 3.2 Arêtes : ce que le nouveau chrome fait vraiment

Seuillées sur un gradient de luminance > 12, hors shell :

| | Maquette A | Maquette B |
|---|---|---|
| arêtes disparues | 41 999 px (2,11 %) | 24 329 px (1,22 %) |
| arêtes apparues | 18 649 px (0,94 %) | 3 576 px (0,18 %) |

Répartition, et ce que chaque pic veut dire :

- **y 160–240, 13 073 px perdus (A)** — l'anneau clair des `Frame` d'aperçu devient un filet sombre : les deux bords d'un même panneau cessent de produire deux arêtes. C'est le chrome CapCut, pas une perte d'information.
- **y 720–800, 10 313 px perdus (A)** — `TIMELINE_ROW` et `TIMELINE_ROW_ALT` fusionnent en `#292929` : l'alternance de raie disparaît, la référence n'a qu'un fond de couloir et des séparateurs de 2 px.
- **y 800–1040, 11 585 px gagnés (A)** — la grille passe de `#393939` à `#494949` (+63 % de luminance) : les graduations et les lignes de beat deviennent lisibles. C'est le seul cas où la maquette ajoute de la structure visible.
- **y 640, 7 125 px perdus (B)** — le contour du champ SCRIPT SOURCE s'efface contre le fond de panneau. **Défaut à corriger au Gate 4** : un champ de saisie sans bordure n'est plus identifiable comme interactif. Voir §7.

### 3.3 Géométrie non touchée

Aucun radius, aucune marge, aucune hauteur n'est modifié par les maquettes A et B, et pour une raison de contrat : la répartition aperçu / timeline est une **préférence de disposition réglée à la souris et persistée** par l'utilisateur. La changer dans une image ferait passer une préférence personnelle pour une norme. Les valeurs du code restent donc les références (`ruler_height = 26.0`, raies 48/58/64/88 selon `expanded × compact`, marge 5,0 ou 4,0 en compact, `editing_studio_composition_ui.rs:1602-1646`).

Les ratios mesurés de la référence (couloir / texte de règle ≈ 8,7 ; barre d'outils / couloir ≈ 0,69) ne sont pas appliqués : le facteur d'échelle de la capture CapCut 1919 × 542 n'est pas connu, donc ses pixels absolus ne sont pas convertibles en points egui. **HYPOTHÈSE non levée.**

## 4. Contrastes mesurés sur les jetons retenus

Méthode WCAG 2.x : linéarisation sRGB par canal, `L = 0,2126R + 0,7152G + 0,0722B`.

| Premier plan | `#141414` | `#1B1B1C` | `#262626` | `#292929` | `#2A2A2A` | `#323232` | `#3B3B3B` |
|---|---|---|---|---|---|---|---|
| `#F5F5F5` texte | 16,6 | 15,8 | **13,9** | 13,3 | 13,2 | 11,4 | **10,3** |
| `#A6A6A6` texte | 7,6 | 7,1 | **6,2** | 6,0 | 5,9 | **5,3** | **4,6** |
| `#00C1CD` accent | 8,3 | 7,8 | **6,9** | 6,6 | 6,4 | 5,8 | 5,1 |
| `#B1B1B1` encre | — | — | 7,1 | 6,8 | 6,7 | 5,9 | 5,2 |
| `#E8FCFE` sur bandeau | `#1A5F64` → **6,9** ; `#004D52` → **9,1** | | | | | | |

Tout ce qui est texte passe ≥ 4,5:1, y compris la pire combinaison retenue (`#A6A6A6` sur la puce `#3B3B3B` = 4,60). Grille, filets et puces sont des éléments non textuels : `#494949`/`#292929` = 1,62:1 et `#3B3B3B`/`#262626` = 1,35:1, ce que la référence fait aussi — la puce se distingue par remplissage, pas par un contour.

**Conséquence vérifiée du contrat :** l'accent teal actuel `#109C80` tombe à **4,39:1** sur `#262626` alors qu'il passait 4,65:1 sur `#192325`. Les titres de panneau étant du texte, garder le teal en le posant sur les fonds CapCut aurait été une régression mesurable. Le passage à `#00C1CD` (6,85:1) est une exigence d'accessibilité, pas une préférence.

## 5. Typographie — ce que la maquette C montre et ce qu'elle ne montre pas

### 5.1 Constat

egui 0.33.3 embarque `Ubuntu-Light.ttf` pour la famille Proportionnelle et `Hack-Regular.ttf` pour Monospace (`epaint-0.33.3/src/text/fonts.rs`, `FontDefinitions::default()`, feature `default_fonts`). Ubuntu-Light est une sans **humaniste** à terminaisons contrastées ; la référence CapCut est une grotesque neutre. C'est la principale raison pour laquelle l'écran actuel ne « lit » pas CapCut à palette égale.

Conséquence directe : **un seul fichier par famille = aucun gras disponible.** Les titres ne se distinguent que par la taille (`Heading` = 18, `Body`/`Button` = 13, `Small` = 9, `Monospace` = 13, `egui-0.33.3/src/style.rs:1308-1319`). Rendre un titre de panneau en Medium demande d'embarquer un second `.ttf`.

### 5.2 Largeurs mesurées, même corps

Différences relevées entre Ubuntu-Light et le substitut grotesque, **en pixels d'image à zoom 2×** (diviser par 2 pour des points egui) :

| Chaîne | corps | Ubuntu-Light | proposé | Δ |
|---|---|---|---|---|
| `Studio de montage` | 18 | 306 | 302 | −1,3 % |
| `Montage vidéo` | 13 | 172 | 167 | −2,9 % |
| `Timeline de composition` | 18 | 394 | 388 | −1,5 % |
| `Position timeline` | 13 | 193 | 187 | −3,1 % |
| `Appliquer les bornes` | 13 | 238 | 233 | −2,1 % |
| `Interpolation` | 13 | 151 | 140 | −7,3 % |
| `Clé au curseur` | 13 | 164 | 167 | **+1,8 %** |
| `Calque 1` | 9 | 70 | 72 | **+2,9 %** |
| `00:00.000` (mono) | 9 | 99 | 90 | −9,1 % |

Lecture honnête : l'écart est faible et **dans les deux sens**. Aucun redimensionnement de conteneur n'est justifié par le seul changement de famille, mais deux chaînes de 9 px prennent jusqu'à +2,9 % — c'est dans les libellés de 9 px (`Calque 1`, en-têtes de clip) qu'il faut vérifier le rognage, pas dans les titres. **Ces chiffres sont ceux d'Arial, pas de la famille finale** : ils sont à recalculer une fois la famille retenue.

### 5.3 Non négociable dans egui 0.33.3

- **Interlettrage : impossible.** `FontTweak` n'expose que `scale`, `y_offset_factor`, `y_offset`. Aucune API de tracking. La maquette C ne montre donc **pas** d'interlettrage, et le brief n'en promet pas.
- **`tnum` : impossible.** Pas de support des tags OpenType. Les timecodes ne peuvent être tabulaires que par la famille Monospace, ce que le code fait déjà (`editing_studio_composition_ui.rs:1820`, `FontId::monospace(9.0)`). À conserver.
- **Poids multiples : fichiers statiques.** Une famille variable ne sert à rien ici.

### 5.4 Substituts déclarés

Arial et Consolas sont utilisés dans la maquette C **faute de la famille finale installée sur ce poste**. Ils prouvent la classe de changement (humaniste → grotesque), pas le rendu final. Arial Medium n'existe pas sur ce poste : la vignette « Medium 500 (PROPOSÉ) » est rendue en Bold et l'image le dit.

### 5.5 Proposition, en attente de validation

Inter (OFL 1.1) en Proportionnelle — Regular + Medium — et JetBrains Mono (OFL 1.1) en Monospace, ou IBM Plex Sans + IBM Plex Mono (OFL 1.1) si une seule famille doit couvrir les deux rôles. Les deux jeux sont sous licence permettant l'inclusion dans un binaire redistribué.

**Aucun fichier de police n'a été ajouté au dépôt et aucun ne le sera sans validation explicite.** Provenance, licence et empreinte seront livrés avec le fichier retenu.

## 6. Écarts de périmètre signalés, non créés

La référence montre des contrôles que l'écran n'a pas. Conformément au contrat, ils sont signalés et **absents des maquettes** : onglets de module dans la barre d'outils (les trois pastilles cyan mesurées à x ≈ 1520–1650), Avatars IA, Dreamina, EditPilot. La barre d'outils de la maquette garde exactement les boutons actuels.

## 7. Défauts visibles sur les maquettes

À corriger au Gate 4, tous deux hérités du procédé ou de l'existant, aucun n'est un ajout de fonction :

1. **Champ SCRIPT SOURCE sans bordure** (maquette B, y ≈ 640) : `#364546` → `#1E1E1E` fait disparaître le contour du champ sur fond `#262626`. Piste de correction : distinguer les deux rôles — filet *entre panneaux* (`#1E1E1E`) et *contour d'un contrôle interactif* (à rester lisible, donc pas `#1E1E1E`). Le Gate 1 n'a pas séparé ces deux rôles, la table de jetons le doit.
2. **Trois contrastes déjà rompus avant ce travail**, hérités de l'existant et non corrigés par les maquettes : glyphe d'outils désactivé (1,94:1), glyphe micro pendant l'enregistrement (3,62:1), glyphe teal sur son propre voile d'activation (3,78:1). Le premier devient `#6C6C6C` → 2,88:1, ce qui reste sous 4,5:1 mais un composant désactivé est exclu de WCAG 1.4.3. Les deux autres sont non textuels et relèvent du seuil 3:1. **Je ne tranche pas** : les corriger change une couleur existante hors de l'objectif « recentrer sur CapCut ».

## 8. Décisions en attente

1. **`editing_studio_composition_ui/animation.rs`** (448 lignes, 12 littéraux, losanges de keyframe et canevas de courbe visibles sur la maquette A) entre-t-il dans le périmètre ? Recommandation : oui.
2. **Bloc mort `editor_timeline_ui` / `paint_timeline`** (`editing_studio_editor_ui.rs:1166-1510`, jamais appelé, ~25 littéraux et deux constantes fantômes) : suppression ou migration ? Recommandation : suppression, mais c'est du retrait de code que la demande n'autorise pas explicitement.
3. **Police** : famille parmi Inter / IBM Plex, et validation de l'ajout des fichiers (Regular + Medium + mono) au dépôt.
4. **Sort des scripts générateurs** : les versionner dans le dossier de maquette pour que la Gate 5 puisse re-soumettre les mêmes images, ou s'en tenir à la table §2.
5. **Contrastes préexistants du §7.2** : corriger ou assumer.

## 9. Revue maquette ↔ code ↔ capture (gate obligatoire)

### 9.1 Maquettes A et B contre la capture appariée

Par construction, le remap est une fonction de la seule couleur (§3.1) : les libellés, contrôles, valeurs et états sont identiques à la capture. La détection automatique d'effondrement de contraste local (seuil texte 4,5:1, pixel contre ses 4 voisins) signale :

| | effondrements ≥ 4,5 → < 4,5 | gains < 4,5 → ≥ 4,5 |
|---|---|---|
| maquette A | 1 526 px | 4 478 px |
| maquette B | 275 px | 3 053 px |

Sur les 1 526 px de A, **1 293 sont un faux positif** : c'est le corps de clip `#004D52` adjacent à son rail de sélection cyan. Mesuré, ce voisinage passe de 4,43:1 à **4,36:1** — un élément non textuel, donc jugé sur 3:1, où il passe. Le même corps de clip contre le couloir passe de 1,29:1 à **1,51:1** (amélioration). L'étiquette `#E8FCFE` sur bandeau `#1A5F64` est à 6,91:1. Les 233 px restants sont des bords de glyphe de 9 px, sous le seuil texte dans les deux images.

**Résultat : aucun effondrement réel.** Le détecteur utilisait le seuil texte sur des adjacences non textuelles.

À noter quand même : un clip **non sélectionné** ne se distingue de son couloir qu'à 1,51:1. C'est exactement le rapport mesuré de la référence (`#004D52` sur `#292929`) : dans CapCut, l'identité d'un clip vient de son bandeau et de son étiquette, pas de son contour. La maquette reproduit ce comportement, elle n'introduit pas le défaut.

### 9.2 Maquettes contre le code

Chaque cible de §2 correspond à une constante ou un site de peinture nommé au Gate 1 §7.3. Trois points vérifiés dans le code, pas dans l'image :

- `apply_studio_theme` (`editing_studio_editor_ui.rs:337-350`) est le point unique qui pose `selection`, `widgets.active` et `widgets.hovered` ; il laisse `widgets.inactive` à la valeur egui `from_rgb(60,60,60)` — c'est bien le `#3C3C3C` mesuré, donc la puce `#3B3B3B` doit y être écrite explicitement.
- Les quatre accents concurrents (`STUDIO_ACCENT`, `TIMELINE_ACCENT`, cyan de barre d'outils, teal des bascules) convergent tous vers `#00C1CD` : la maquette ne peut pas être obtenue sans les unifier, ce qui est le critère « un seul propriétaire des jetons ».
- La règle est peinte en `FontId::monospace(9.0)` (`editing_studio_composition_ui.rs:1820`) : le maintien des timecodes en Monospace (§5.3) est déjà la réalité du code, pas une contrainte nouvelle.

### 9.3 Maquette C contre les deux sources

Les 14 chaînes du spécimen sont recopiées à l'identique depuis les captures ; aucune n'a été reformulée. Les espacements entre blocs du spécimen ne reproduisent pas les hauteurs réelles : C est un spécimen de lettres, pas une disposition. Les largeurs de §5.2 sont mesurées sur Arial, substitut déclaré, et non sur la famille proposée.

## 10. Ce que ce Gate ne prouve pas

- Rien n'est prouvé côté **WebView2 / PixiJS** : les pixels d'aperçu vidéo viennent du runtime CEF absent de ce build. Les maquettes ne montrent que le cadre noir.
- **Non capturés** et donc absents des maquettes : `FrameReview`, `VideoReview`, l'onglet Rendus, le modal de planche, les 5 fenêtres de `editing_studio_render_ui.rs`, les dispositions compacte et étendue de la timeline, tous les menus déroulants et voiles.
- La maquette C est un **spécimen**, pas une disposition : ses espacements entre blocs ne prétendent pas reproduire les hauteurs réelles.
- Les largeurs §5.5 sont celles d'Arial ; la famille finale peut les déplacer.
- Aucun test, aucune compilation n'a été exécuté pour ce Gate : il ne change pas de code.
