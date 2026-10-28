# Étape 1 — inventaire code ↔ capture (écran Studio de montage)

Autorité : la demande utilisateur du 28 octobre 2026 (« recentrer le visuel sur le langage CapCut, aucun comportement métier ne change, maquette avant code »). Les décisions antérieures du 26–27 octobre restent valables : pistes génériques mixtes, voiles limités au viewport Studio, menu **+** partagé Timeline / Montage vidéo.

Tout ce qui suit a été relu dans les sources de la révision `cd87b507` (arbre de travail propre pour `src/`). Deux jeux de pixels ont été mesurés, tous deux avec ImageMagick 7.1.2-31, canal par canal, et jamais à l’œil :

- la référence CapCut [`../studio-capcut-timeline-2026-10-26/reference/capcut-timeline.png`](../studio-capcut-timeline-2026-10-26/reference/capcut-timeline.png) (1919 × 542, facteur d’échelle inconnu → ratios seulement, §4) ;
- six captures natives du binaire courant de ce worktree, 1920 × 1032, framebuffer egui (§7).

## 1. Périmètre réel constaté

La demande liste huit fichiers. Le code de cet écran en possède **neuf**, et deux affirmations de l’énoncé sont fausses.

| # | Fichier | Lignes | Constructions `Color32` | Statut |
|---|---|---|---|---|
| 1 | `src/app/editing_studio_theme.rs` | 5 | 3 | dans la liste |
| 2 | `src/app/editing_studio_ui.rs` | 686 | 4 | dans la liste |
| 3 | `src/app/editing_studio_editor_ui.rs` | 1557 | 47 | dans la liste |
| 4 | `src/app/editing_studio_composition_ui.rs` | 2776 | 54 | dans la liste |
| 5 | `src/app/editing_studio_text_audio_ui.rs` | 2155 | 15 | dans la liste |
| 6 | `src/app/editing_studio_design_ui.rs` | 1514 | 26 | dans la liste |
| 7 | `src/app/editing_studio_rush_ui.rs` | 926 | 12 | **ajouté par l’accord utilisateur du 28 octobre** |
| 8 | `src/app/editing_studio_render_ui.rs` | 1410 | 11 | **ajouté par l’accord utilisateur du 28 octobre** |
| 9 | `src/app/editing_studio_composition_ui/animation.rs` | 448 | 12 | **hors de la liste — décision à rendre (§2)** |

Total mesuré : **185 constructions `Color32`, dont 121 triples RVB distincts**, et seulement **3 centralisés** dans `editing_studio_theme.rs`. Le critère d’acceptation « zéro `Color32` littéral résiduel dans les fichiers de l’écran » porte donc sur **182 sites**, pas sur « 7 constantes dupliquées ».

Corrections apportées à l’énoncé vérifié :

- Les cinq fonctions de panneau (`preview_panel`, `transport_controls`, `inspector_panel`, `draw_timeline_panel`, `paint_timeline`) sont dans **`editing_studio_composition_ui.rs`**, pas dans `editing_studio_editor_ui.rs`. Les numéros de ligne cités (942 / 1033 / 1076 / 1578 / 1891) sont corrects pour ce fichier-là.
- `editing_studio_screen` est à `editing_studio_ui.rs:15`, pas `:14`.
- `editing_studio_editor_ui.rs:16-24` contient bien 9 constantes dont 7 littérales, mais ce ne sont pas les seules : `editing_studio_composition_ui.rs:21-34` en déclare 14 autres, `editing_studio_text_audio_ui.rs:15-19` 5, `editing_studio_design_ui.rs:9-14` 6.

## 2. Décisions que je ne prends pas en silence

### 2.1 `editing_studio_composition_ui/animation.rs` (448 lignes, 12 couleurs)

C’est un sous-module de `editing_studio_composition_ui`, donc **indirectement dans le dossier** mais **absent de la liste exhaustive** du périmètre. Il dessine des éléments visibles de cet écran : losanges de keyframe (±4,5 px, couloirs de 6 px, 6 couloirs), canevas de courbe de hauteur 70,0 px, et les quatre couleurs de propriété `76,205,197` / `126,181,255` / `196,144,255` / `241,192,101` dans l’inspecteur d’animation.

- **Option A — l’inclure.** Coût : le périmètre déclaré devient faux et il faut le rectifier dans la demande. Bénéfice : le critère « un seul propriétaire des jetons » est réellement atteint ; sinon 12 littéraux restent orphelins et la règle « grep preuve » est violée dès la livraison.
- **Option B — l’exclure.** Coût : la maquette montrera un bloc d’inspecteur dont les couleurs ne suivent pas la table de jetons, et le grep de preuve devra être écrit avec une exclusion explicite, ce qui affaiblit la vérification.

Recommandation : **A**, sans changement de comportement (le module ne peint que des formes).

### 2.2 Bloc mort `editor_timeline_ui` / `paint_timeline`

`editing_studio_editor_ui.rs:1166-1249` (`editor_timeline_ui`) et `:1251-1510` (`paint_timeline`) ne sont **jamais appelés**. Preuve : `editor_timeline_ui` n’a qu’une occurrence dans tout le crate — sa propre définition. Son unique `paint_timeline` est appelé en `:1238`, à l’intérieur de lui-même. La timeline vivante est `editing_studio_composition_ui.rs:1891`, appelée en `:1660`.

Ce bloc traîne ~25 littéraux et porte les deux constantes `TIMELINE_FILL (22,30,33)` et `TIMELINE_CANVAS (15,22,24)`, qui ne peignent rien.

- **Option A — le supprimer.** Coût : ~345 lignes retirées. Le contrat dit « tu peux réécrire le dessin, pas le sens » ; retirer du code mort ne change aucun dessin à l’écran, mais c’est une suppression que la demande n’autorise pas explicitement. Bénéfice : 25 sites de migration en moins et deux constantes fantômes éliminées.
- **Option B — le migrer quand même.** Coût : traduire en nouveaux jetons 25 couleurs qui ne s’affichent jamais, et conserver un faux propriétaire de tokens. Avantage : diff strictement limité à la couleur.

Recommandation : **A**, mais je n’agis qu’avec un accord explicite.

### 2.3 Contrastes déjà rompus avant tout changement

Trois paires échouent aujourd’hui, sans lien avec la reference CapCut :

| Élément | Couleurs | Ratio | Lieu |
|---|---|---|---|
| Glyphe désactivé de la barre d’outils | `(82,82,82)` sur `#262626` | **1,94:1** | `editing_studio_rush_ui.rs:629` |
| Glyphe micro pendant l’enregistrement | `(218,73,72)` sur `#262626` | **3,62:1** | `editing_studio_rush_ui.rs:463` |
| Glyphe teal sur son propre voile d’activation | `(13,166,143)` sur `(33,62,58)` | **3,78:1** | `editing_studio_rush_ui.rs:591` + `:617-626` |

Le critère 4 (« contraste ≥ 4,5:1 conservé sur le texte de statut, mesuré ») est satisfait pour les textes de statut actuels, mais ces trois états non textuels sont déjà sous le seuil. Les corriger change une couleur existante ; les laisser conserve un défaut. Je les signale et je ne tranche pas.

## 3. Les quatre accents concurrents

Un seul écran, quatre « couleurs d’action » différentes, aucune dans le fichier de jetons :

| Nom | Valeur | Où elle peint | Contraste sur `#262626` |
|---|---|---|---|
| `STUDIO_ACCENT` | `(16,156,128)` | titres de panneau `SCRIPT SOURCE`, `INSPECTEUR`, `PARTITION TEMPORELLE`, liseré de sélection, `selection.stroke` | **4,39:1 — échoue** |
| `TIMELINE_ACCENT` | `(0,182,195)` | courbe d’animation, grid et repères actifs de la timeline | 6,11:1 |
| cyan de la barre d’outils | `(0,190,202)` | glyphe **+**, anneau de focus des boutons d’icône | 6,64:1 |
| teal des bascules | `(13,166,143)` | état actif visé/aimanté/lié (3 copies littérales + 1 défaut) | 4,95:1 |
| CapCut mesuré | `(0,193,205)` `#00C1CD` | référence | 6,85:1 |

Conséquence directe pour le critère 4 : **si les fonds passent au neutre CapCut `#262626`, l’accent teal actuel `(16,156,128)` tombe à 4,39:1 et échoue** là où il réussissait 4,65:1 sur `#192325`. Les titres de panneau sont du texte : ce serait une régression mesurable. Le rapprochement vers le cyan CapCut n’est donc pas une préférence esthétique, c’est la seule issue qui garde le seuil.

## 4. Jetons CapCut mesurés (référence 1919 × 542)

Chaque valeur est le pixel le plus fréquent de la zone indiquée, ou le pic d’encre pour un texte.

| Jeton | Valeur mesurée | Zone d’où elle est tirée |
|---|---|---|
| fond application | `#141414` `(20,20,20)` | gouttière x 1–8 à y 300 ; liseré x 1786+ à y 300 |
| fond panneau / barre d’outils / règle | `#262626` `(38,38,38)` | 400×24 à y 6 (100 %) ; règle y 37–111 |
| fond couloir de piste | `#292929` `(41,41,41)` | 600×60 à y 120 (96,7 %) |
| fond en-tête de piste | `#2A2A2A` `(42,42,42)` | colonne x 9–131 à y 300 (92,1 %) |
| séparateur de couloir | `#262626` sur 2 px | scan vertical x 1000, y 164–165, 218–219, 272–273, 326–327 |
| fond couloir audio (bas) | `#323232` `(50,50,50)` | 400×40 à y 470 (100 %) |
| bordure / séparateur interne | `#1E1E1E` `(30,30,30)` sur 1 px | ligne y 36 sous la barre d’outils |
| grille / repères secondaires | `#494949` `(73,73,73)` | repères de règle à y 44 |
| texte primaire | `#FFFFFF` → `#F5F5F5` | tête de curseur y 39–44 ; icoles d’en-tête de piste |
| texte secondaire (reçue) | `#6C6C6C` `(108,108,108)` | libellés de temps de la règle, x 901–922 |
| encre icoles barre d’outils | `#B1B1B1` `(177,177,177)` | 20×20 à x 18, y 8 (40 px, pic `#D5D5D5`) |
| encre icoles en-tête de piste | `#F7F7F7` `(247,247,247)` | 24×14 à x 62, y 294 |
| accent | `#00C1CD` `(0,193,205)` | 28×24 à x 1560, y 8 (10,7 %) |
| fond de bouton actif | `#1B1B1C` `(27,27,28)` | même zone (36,0 %) |
| fond de puce / bouton flottant | `#3B3B3B` `(59,59,59)` | 30×24 à x 140, y 478 (83,3 %) |
| bandeau d’en-tête de clip | `#1A5F64` `(26,95,100)` | 90×10 à x 450, y 228 (45,6 %), variante `#0D565B` |
| étiquette de clip | ≈ `#E8FCFE` `(232,252,254)` | pic d’encre du bandeau précédent |
| curseur de lecture | `#FFFFFF`, 2 px | x 182–183 à y 300 |

Géométrie mesurée : barre d’outils **36 px**, règle **75 px** (y 37→111), **couloir 52 px + séparateur 2 px (pas de 54 px)**, colonne d’en-tête de piste **123 px** (x 9→131) avec 5 icoles espacées de **24 px**, gouttière gauche **8 px**, texte de règle haut de glyphe **6 px** (y 43–48).

**HYPOTHÈSE à lever avant d’utiliser ces px comme points egui** : la capture fait 1919 × 542 et son facteur d’échelle réel n’est pas connu. Les **ratios** sont solides (couloir / texte de règle ≈ 8,7 ; barre / couloir ≈ 0,69), les valeurs absolues ne le sont pas. La table d’implémentation n’emploiera que des ratios ou des valeurs déjà présentes dans le code.

## 5. Ce que la référence montre et que l’écran n’a pas — écarts de périmètre, pas des idées

Interdiction de l’énoncé : « si CapCut montre un contrôle absent chez nous, tu ne le crées pas : tu le signales ». Constaté dans la capture de référence :

| Contrôle CapCut | Preuve | Chez nous |
|---|---|---|
| onglets de module dans la barre d’outils | 3 pastilles cyan `#00C1CD` sur `#1B1B1C`, x ≈ 1520–1650, y 8–32 | aucun ; les vues sont un sélecteur de l’en-tête du Studio |
| bouton crayon flottant bas-gauche | `#3B3B3B` à x 140, y 478 | aucun |
| pilule « EditPilot » bas-droite | `#3B3B3B` + libellé, x ≈ 1780–1900, y 500 | aucun |
| menu déroulant sous l’aimantation | chevron collé à l’icone, x ≈ 1690 | aucune ; bascule binaire (`rush_ui.rs:470-497`) |
| verrou / œil / haut-parleur par piste | 5 glyphes par en-tête, x ≈ 17, 46, 70, 94, 118 | **les 5 glyphes sont peints** (`composition_ui.rs:2621-2695`) **mais n’ont aucun état métier** — c’est de la décoration |
| 7 couloirs + couloir audio séparé | couloirs à y 112, 166, 220, 274, 328, 382 + bande `#323232` | hauteur de couloir calculée et bornée 22…88 px, pas de couloir audio distinct |

## 6. Correspondance vue ↔ fichier (pour la maquette)

| Vue (`EditingStudioView`) | Propriétaire réel | Fichier |
|---|---|---|
| `Timeline` | `composition_editor_ui(..., true)` → `draw_timeline_panel` | `editing_studio_composition_ui.rs` + `editing_studio_rush_ui.rs` (barre) |
| `TextAudio` (Montage vidéo) | même propriétaire, `expanded=false` | idem |
| `TextAudioWorkshop` | `text_audio_workbench_ui` | `editing_studio_text_audio_ui.rs` |
| `FrameReview` | `frame_review_layout` | `editing_studio_design_ui.rs` |
| `VideoReview` | `video_review_layout` | `editing_studio_render_ui.rs` |
| onglet « Rendus » de la bibliothèque | `render_list_ui` | `editing_studio_render_ui.rs` |
| modale planche | `design_board_modal` | `editing_studio_design_ui.rs` |
| 5 fenêtres (`Commentaires proches`, `Préparer la demande…`, `Ajouter un rendu`, `Informations de la version`, `Historique du commentaire`) | `render_ui.rs:444/963/1057/1143/1194`, appelées depuis `editing_studio_ui.rs:304-307` | `editing_studio_render_ui.rs` |

## 7. Capture ↔ code — preuve prise sur le binaire courant (28 octobre, 02 h)

### 7.1 Comment la capture a été produite

- Binaire : `native/track-content-desktop/target/debug/track-content-desktop.exe`, 79 794 688 octets, construit le 28 octobre 01:55 depuis `cd87b507` avec `--locked --offline --jobs 4 --bin track-content-desktop --features gui-diagnostics` (exit 0). C’est le premier binaire de ce worktree ; l’obstacle `include_bytes!` décrit plus haut a été levé par la copie des trois médias ignorés par git.
- **Profil isolé, aucun écrit sur le profil réel.** `TRACK_CONTENT_DESKTOP_DATA_DIR` pointait vers `…\Temp\tc-studio-cap-20261028\TrackContent\Desktop`. Le profil du poste (`C:\Users\kevin\.track-content\TrackContent\Desktop`) n’a pas été ouvert par cette instance. Pour que l’écran affiche de vraies données plutôt qu’un état vide, `track-content.db` (43 Mio) et `editing-studio/` (211 Mio) y ont été **copiés** ; `editing-studio-profile` (cache EBWebView, 91 Mio) a été omis, il n’intervient pas dans le framebuffer egui.
- Fenêtre : portée à 1920 × 1032 points egui (`pixels_per_point` = 1) par `ShowWindow(SW_MAXIMIZE)` sur le HWND du PID de l’instance (écran unique 1920 × 1080). Aucun fichier de l’application n’est touché par cela.
- Pilotage : `agent-control.mjs --executable <exe du worktree>` avec la même variable d’environnement ; commandes `status`, `studio … timeline|text_audio_workbench|video`, `input` (clics), `snapshot`.
- Projecteur de capture : `scope: egui_framebuffer`, 1920 × 1032, SHA-256 consigné par le reçu.

### 7.2 Les six captures livrées

Répertoire [`baseline/`](baseline/). Toutes en 1920 × 1032, projet réel `projet-777d310e-93ff-4e7c-b546-838c5ce79553` (« Expérience avec une bouteille Mirinda »), composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, révision 54, 4 pistes, 3 clips. Ces données sont **réelles**, pas un fixture.

| Fichier | État réellement affiché |
|---|---|
| `00-montage-video-1920x1032.png` | onglet **Montage vidéo** : MONTAGE / APERÇU DU MONTAGE / INSPECTEUR + timeline des rushs (« Piste 1…4 ») |
| `01-timeline-1920x1032.png` | onglet **Timeline** : « Timeline de composition », bascules Médias / Séquences / Inspecteur, couloirs « Calque 1…4 », clip vidéo cyan + 2 clips texte |
| `02-texte-audio-1920x1032.png` | onglet **Texte & audio** (`TextAudioWorkshop`) : SCRIPT SOURCE, APERÇU, INSPECTEUR à 4 rubriques dépliables, PARTITION TEMPORELLE à 7 rangées |
| `03-probe-video-view-fallback-1920x1032.png` | **sonde d’écart**, pas une vue : `studio … video` revient à `view=text_audio` avec `render_id=""` |
| `04-timeline-clip-selected-1920x1032.png` | Timeline, clip sélectionné (`selected_clip_id=ae9a69c1-…`), curseur déplacé à 6,067 s, panneau Inspecteur fermé |
| `05-timeline-inspector-open-1920x1032.png` | Timeline, même sélection, Inspecteur ouvert : Position timeline / Entrée source / Durée / Appliquer les bornes + section ANIMATION (Opacité, Valeur, Clé au curseur, Interpolation, courbe) |
| `90-other-screen-accueil-1920x1032-before.png` | **Accueil**, même fenêtre et même taille : référence « avant » du point 5 du contrat de non-régression (autres écrans identiques au pixel après la bascule) |

### 7.3 Vérification dans le sens capture → code

Chaque valeur mesurée sur les pixels a été retrouvée à une ligne précise. Aucun pixel mesuré ne reste inexpliqué.

| Zone mesurée | Hex rendu | Constante / ligne | Verdict |
|---|---|---|---|
| fond du Studio (00, 01) | `#0E1416` (14,20,22) | `STUDIO_CANVAS`, `editing_studio_theme.rs:1` ; posé par `app.rs:3968-3970` | concordant |
| fond de panneau (00, 01, 02) | `#192325` (25,35,37) | `PANEL` / `PANEL_FILL` / `PANEL` local : `composition_ui.rs:21`, `editor_ui.rs:16`, `text_audio_ui.rs:15` | concordant — **la même valeur écrite à 3 endroits** |
| onglet sélectionné (01) | fond `#1B4B40` (27,75,64) + liseré `#109C80` (16,156,128) | `apply_studio_theme` : `editor_ui.rs:341` (`widgets.active.bg_fill`) et `:342` (`fg_stroke` = `ACCENT`) | concordant |
| barre d’outils timeline (00, 01) | `#262626` (38,38,38) | `TIMELINE_BG`, `composition_ui.rs:26` | concordant |
| règle (00, 01) | `#232323` (35,35,35) | `TIMELINE_HEADER`, `composition_ui.rs:27` ; posé par `paint_timeline_ruler:1783` | concordant |
| encre des timecodes (01) | pic rendu `#848484` (132) | encre déclarée `from_rgb(140,140,140)`, `composition_ui.rs:1820`, `FontId::monospace(9.0)` | concordant au détail près que **le pic antialiasé est 132, pas 140** |
| ligne de règle (01) | `#5C5C5C` (92,92,92) | `composition_ui.rs:1812` | concordant |
| séparateur vertical de règle (01) | `#3D3D3D` (61,61,61) | `composition_ui.rs:1789` | concordant |
| couloir pair (00, 01) | `#2B2B2B` (43,43,38→43) | `TIMELINE_ROW`, `composition_ui.rs:28` | concordant |
| couloir impair (00, 01) | `#282828` (40,40,40) | `TIMELINE_ROW_ALT`, `composition_ui.rs:29` | concordant |
| couloir sélectionné (00, 01) | `#2F3839` (47,56,57) | `composition_ui.rs:1958` | concordant |
| icoles d’en-tête de piste (00) | `#9A9A9A` (154,154,154) | `composition_ui.rs:2621-2695` | concordant — et confirme qu’elles sont **décoratives** : les 5 glyphes sont peints sur la piste 1 sélectionnée comme sur les autres, aucun état verrou/œil/muet n’existe |
| bordure extérieure du panneau timeline (01) | `#363636` (54,54,54) | `composition_ui.rs:1602` | concordant — **différent de `STUDIO_BORDER` (54,69,70)** : deux « bordures 54 » coexistent |
| bandeau d’en-tête de clip vidéo (00, 01) | `#006F7B` (0,111,123) | `composition_ui.rs:2229` | concordant |
| corps de clip vidéo (01) | `#303F41` (48,63,65) | `TIMELINE_CLIP_FILL`, `composition_ui.rs:33` | concordant |
| clip texte (01) | `#1F5B44` (31,91,68) | `composition_ui.rs:2160` | concordant |
| règle de la PARTITION TEMPORELLE (02) | `#1F2729` (31,39,41) | `text_audio_ui.rs` (rampe propre à l’atelier) | concordant |
| graduations (02) | `#3A4647` (58,70,71) | idem | concordant |
| rangées (02) | `#222728` (34,39,40) et `#262B2C` (38,43,44) | idem | concordant |
| clip « Votre texte » (02) | `#187081` (24,112,129) | idem | concordant |
| zone de saisie SCRIPT SOURCE (02) | `#0A0A0A` (10,10,10) | champ de texte egui | concordant avec `Visuals::dark()` ; **indépendant de toute constante du Studio** |
| boutons « Importer », onglets « Séquences / Médias » (00) | `#3C3C3C` (60,60,60) | **aucune constante du Studio** | écart : c’est `widgets.inactive.bg_fill = from_gray(60)` de `Visuals::dark()` (`egui-0.33.3/src/style.rs:1536`). Le gris par défaut d’egui fuit dans l’écran |
| ascenseur bas de timeline (01) | `#676767` (103,103,103) | `rush_ui.rs` (pouce du zoom) | concordant |

### 7.4 Vérification dans le sens code → capture

Trois points où le code attend un contrôle et où la capture l’a (ou non) montré :

- **Le bandeau d’onglets a changé de contenu entre les builds.** La capture du 26 octobre (`../studio-design-board-left-modal-2026-10-14/capture-inline-real-project-1920x1032-post-build-2026-10-26.png`, même projet) montrait **quatre** onglets : Montage vidéo / Frame sélectionnée / Lecteur vidéo / Timeline. Le binaire de `cd87b507` en montre **trois** : Montage vidéo / Timeline / Texte & audio. La maquette doit reproduire l’état de `cd87b507`, pas celui du 26 octobre. Les vues `FrameReview` et `VideoReview` existent toujours dans le code (§6) mais ne sont plus atteignables par un onglet dans cet état de projet.
- **`studio … video` ne change rien de visible** : reçu `ok`, puis `view=text_audio`, `render_id=""`, `version_id=""`. Sans rendu enregistré, la vue Lecteur vidéo n’est pas rendue. Consigné par `03-probe-video-view-fallback-1920x1032.png`.
- **`PROJET ACTIF` est absent de la capture**, conformément au code : le combobox est sous `#[cfg(not(windows))]` (`editing_studio_ui.rs`), donc jamais rendu ici. C’est un accord code ↔ capture, pas un écart.
- Les 18 commandes de la barre d’outils de `rush_ui.rs:313-557` sont toutes visibles sur `00` et `01` (les 3 premières sont masquées par le survol du curseur sur `01`, la zone « + / Calque » est identique). Les 4 champs de l’Inspecteur et la courbe d’animation (`animation.rs`) apparaissent sur `05` : **cette surface peinte est bien dans le parcours visible de l’écran**, ce qui rend la question §2.1 non théorique.

### 7.5 Contrastes mesurés sur le rendu courant (critère 4 de l’énoncé)

Le WCAG se calcule sur les couleurs déclarées ; j’ai calculé les deux, déclarée et pic antialiasé, parce que l’énoncé exige « mesuré, pas supposé ».

| Couple | Déclaré | Pic rendu | Verdict déclaré |
|---|---|---|---|
| Timecode `#8C8C8C` sur `#232323` | (140,140,140) / (35,35,35) | pic utile 132 / 35 → **4,20:1** | **4,67:1 passe** ; mais à 9 px monospace le pic antialiasé tombe sous le seuil. Le risque réel est la taille, pas le couple |
| Encre d’onglet sélectionné sur `#1B4B40` | (226,236,233) / (27,75,64) | — | 8,18:1 passe |
| `MUTED` sur panneau | (158,177,173) / (25,35,37) | — | 7,14:1 passe |
| `STUDIO_ACCENT` sur panneau | (16,156,128) / (25,35,37) | — | 4,65:1 passe de justesse ; **sur fond neutre `#262626` il tombe à 4,39:1 et échoue** — c’est ce qui fait du passage au cyan une exigence de correction, pas un goût (§4) |
| Icônes d’en-tête de piste sur couloir sélectionné | (154,154,154) / (47,56,57) | — | **4,28:1 sous 4,5** ; 5,03:1 sur `#2B2B2B`. Ce sont des glyphes décoratifs sans état : le seuil applicable est le 3:1 de contraste non textuel, qu’ils passent dans les deux cas |
| Boutons egui par défaut (fuite `Visuals::dark()`) | (180,180,180) / (60,60,60) | — | 5,32:1 passe |
| Texte `noninteractive` egui sur fond `noninteractive` | (140,140,140) / (27,27,27) | — | 5,12:1 passe |
| Survol d’onglet | (240,240,240) / (35,52,51) | — | 11,44:1 passe |

Les valeurs egui par défaut sont lues dans `egui-0.33.3/src/style.rs:1525-1566` (`Widgets::dark()`), pas déduites.

### 7.6 Ce que la capture ne peut pas prouver ici

- Le lecteur : la zone APERÇU est noire sur les six captures. Le framebuffer egui n’inclut pas les pixels WebView2, et le runtime CEF 154 est absent à côté de ce binaire (`runtime_identity_validation: failed`, message « Le runtime CEF 154 compatible est absent près du logiciel »). Les espaces Outils web et HyperFrames rapportent aussi une erreur (`SUPERVISOR_EXIT`, CLI HyperFrames introuvable). **Ces erreurs viennent de l’isolation du profil et de l’absence de bundle, pas de l’écran** ; elles sont consignées pour que la maquette n’imite jamais un aperçu noir comme s’il était voulu.
- Un incident de pilotage à signaler : après deux clics injectés dans la barre de titre (visées 1745,18 puis 1730,18 — le second a été accepté puis n’a rien changé de mesurable), la fenêtre s’est retrouvée à **160 × 28** points, taille minimale. Elle a été agrandie de nouveau. Je n’ai pas établi la cause ; les captures ci-dessus ont toutes été prises à 1920 × 1032 vérifié par `status` avant et après, donc leur géométrie est sûre, mais je ne peux pas affirmer que le clic en barre de titre est étranger à ce rétrécissement.

**Conséquence sur les gates** : la comparaison code ↔ capture est complète pour les trois onglets atteignables et deux états de sélection. Elle reste incomplète pour `FrameReview`, `VideoReview`, l’onglet « Rendus » et la modale de planche (§8). Gate 2 peut ouvrir.

## 8. Ce qui n’a pas été observé

- Vues `FrameReview`, `VideoReview`, onglet « Rendus » de la bibliothèque, modale planche et les 5 fenêtres de `render_ui.rs` : inventoriées dans le code, **jamais capturées** ici — aucune n’est atteignable dans l’état de projet disponible (aucun rendu, aucune version, `board_revision: 0`).
- États d’erreur, de chargement et vide du Studio : non déclenchés volontairement (les déclencher aurait écrit dans la base de ce profil copié).
- Comportement sous `compact` (fenêtre étroite) et sous `expanded` : les hauteurs de couloir 22…88 px et le seuil 1180 px sont lus dans le code, pas vus rendus.
- Rendu réel du lecteur WebView2 et de l’aperçu PixiJS : hors framebuffer ; le runtime CEF est absent de ce build.
- Police : le paquet Proportional par défaut d’egui 0.33.3 est `Ubuntu-Light` (+ NotoEmoji + emoji-icon-font), le Monospace est `Hack` (+ les deux mêmes) — prouvé dans `epaint-0.33.3/src/text/fonts.rs:318-372`. `FontTweak` n’expose que `scale` et `y_offset_scale` : **pas de variables fonts, pas de tags OpenType, donc `tnum` est impossible** ; les timecodes tabulaires devront passer par la famille Monospace et les graisses par des fichiers statiques distincts.
- Les 4 dernières captures n’ont pas été comparées image à image avec un rendu CapCut : cette comparaison est le travail de Gate 2, pas de celle-ci.
