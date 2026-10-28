# Studio de montage — inventaire code ↔ capture — 28 octobre 2026

## Objet et preuves

Cet inventaire précède toute modification visuelle. Il compare la capture CapCut fournie par l’utilisateur au code Rust courant, puis aux captures du build diagnostique courant des deux vues demandées.

| Preuve | Chemin | Taille | SHA-256 |
|---|---|---|---|
| Référence CapCut (utilisateur) | `C:/Users/kevin/.qoder/tmp/C--Users-kevin-Allproject-track-content/images/5ee11c2a-cfd5-4e00-a8a5-cc75d9371e27/78eeada9-286f-4bab-8ca9-3165ecc47d9b.png` | 1919 × 1032 | `35cd937bcd20f2146b9de1b30246111d785c2074d4a94de4dafe0d29b4e93d65` |
| Capture native — vue **Timeline** | [`baseline/timeline/editing-studio-timeline.png`](baseline/timeline/editing-studio-timeline.png) | 1920 × 1028 | `c03914782ee9e04bbf9bf4a399ca30554574b488cc80f4901612fc907f6e35f5` |
| Capture native — vue **Texte & audio** | [`baseline/text-audio/editing-studio-text-audio.png`](baseline/text-audio/editing-studio-text-audio.png) | 1920 × 1028 | `c62d1479d9f33715f898b569816492617f77b2bde5d62d6d38069256bd644135` |
| Exécutable diagnostique | `native/track-content-desktop/target/debug/track-content-desktop.exe` | 79 444 992 octets | `abb5862e987e91fca1adb4c33f9918d9ea5b4d6fcb25030299aadc28d9e9a1cd` |
| Maquette — vue **Timeline** | [`timeline-restyle-1920x1028.png`](timeline-restyle-1920x1028.png) (source [`render-studio-mockups.mjs`](render-studio-mockups.mjs)) | 1920 × 1028 | `9f6fafe5c3ad8bdcf0772fc0df2e4273372e33202cf4160da31879831802d5b9` |
| Maquette — vue **Texte & audio** | [`text-audio-restyle-1920x1028.png`](text-audio-restyle-1920x1028.png) | 1920 × 1028 | `bd7f6b4e097f4c61ec6c53a6ea0a6e12027197fd0b8bf5c16dd3a3e909867284` |

Les deux captures viennent de l’exécutable ci-dessus, construit avec `--features gui-diagnostics` le 28 octobre 2026. Elles utilisent le harnais officiel `packaging/test-gui-snapshots.mjs` avec un profil temporaire isolé, le projet synthétique `gui-fixture` et la fixture `composition` :

```text
node native/track-content-desktop/packaging/test-gui-snapshots.mjs \
  --executable .../target/debug/track-content-desktop.exe \
  --output-dir .../baseline/<vue> --working-dir .../track_content \
  --surface editing-studio-timeline|editing-studio-text-audio \
  --size 1920x1028 --studio-fixture composition
```

Les libellés, données et clips visibles sont synthétiques (`Diagnostic natif — fixture synthétique`, `Montage multi-assets`, `Plan vidéo.mp4`, `La bouteille semble ordinaire.`). Aucune donnée de projet réelle n’est affichée. Le framebuffer egui ne contient pas les pixels WebView2 du lecteur : la zone d’aperçu est noire dans les deux captures, comme lors des vagues précédentes.

Le harnais écrit le PNG après environ 40 secondes, puis met plusieurs minutes à rendre la main ; les deux captures ont donc été lancées séquentiellement et vérifiées par présence du PNG. Un bail `native-gui-diagnostic` resté attaché à un processus de harnais bloqué a dû être libéré pour la seconde capture.

## 1. Référence CapCut — valeurs mesurées

Toutes les valeurs ci-dessous sont échantillonnées dans l’image de référence aux coordonnées indiquées. Une valeur non mesurable est marquée **HYPOTHÈSE**.

### Surfaces

| Zone | Coordonnée | Hex | Rôle déduit |
|---|---|---|---|
| Barre du haut | (960, 10) | `#141414` | fond de la barre titre / actions |
| Bande modules + en-têtes de panneaux | (960, 45) et (100, 60) | `#303030` | une seule bande continue y 36–76 |
| Corps des panneaux gauche, centre, droite | (100, 200), (1700, 300) | `#262626` | surface de panneau |
| Tuiles / cartes médias | (320, 300) | `#3B3B3B` | carte surélevée sur panneau |
| Vidéo affichée | (980, 200) | `#000000` | lettrage du lecteur (vidéo 9:16 centrée ≈ 189 × 336 px) |
| Barre d’outils timeline | (960, 505) | `#262626` | toolbar de la timeline |
| Canapé / règle / rangées de base | (960, 700), (960, 640) | `#292929` | canvas de timeline |
| Gouttière des contrôles de piste | (60, 700) | `#2A2A2A` | colonne de contrôles |
| Rangée sélectionnée | (500, 790) | `#2D2D2D` | piste active |
| Séparateur / bord | y 1015–1020 | `#404040` | séparateur et bord de panneau |
| Accent | bouton Exporter (1785, 18) | `#11C1CE` (cœur `#00C1CD`) | accent turquoise |
| Texte lumineux | échantillonnage des titres | `#E0E5E5` | texte primaire |
| Texte secondaire | échantillonnage | `#8C8C8C`–`#979797` | texte secondaire ; `#8C8C8C` = 4,50:1 sur `#262626`, `#979797` = 5,18:1 |
| Icônes | barre d’outils | `#C9C9C9` | icônes neutres |
| Curseur de lecture | x ≈ 183 | `#F5F5F5` (ligne 1 px) | playhead |
| Texte sur accent | bouton Exporter | `#FFFFFF` | 2,19:1 sur `#00C1CD` — échoue AA |

### Géométrie mesurée

| Élément | Mesure |
|---|---|
| Barre du haut | y 0–35, hauteur 36 px |
| Bande modules + en-têtes | y 36–76, hauteur 41 px |
| Gouttière entre panneaux | 7 px (`#141414`) : x 657–663, 1309–1315 |
| Panneaux | gauche x 9–656, centre x 664–1308, droite x 1316–1910 |
| Barre d’outils timeline | y 491–522, hauteur 32 px |
| Bande sous la toolbar | y 524–625, 102 px — zone vide dans la référence |
| Règle | y 626–649, hauteur 24 px |
| Rangées de pistes | 84 ± 1 px (652–736, 740–822) |
| Gouttière de pistes | x 9–131, largeur 123 px |
| Barre du bas | y 1023–1030, hauteur 8 px (`#141414`) |
| Bouton primaire | hauteur ≈ 28 px, rayon ≈ 6 px (**HYPOTHÈSE** mesurée sur Exporter) |
| Bouton secondaire Partager | hauteur ≈ 28 px, rayon ≈ 6 px, fond ≈ `#3B3B3B` |
| Icônes de la barre timeline | ≈ 16 px, zones cliquables ≈ 28 × 28 px (**HYPOTHÈSE**) |
| Barre d’onglets modules | 11 onglets, soulignement turquoise de 2 px sous l’onglet actif (`Multimédia`) |
| Rayon des panneaux | 0–4 px (**HYPOTHÈSE** : les coins de panneaux sont presque droits) |
| Rayon des clips | 4 px (**HYPOTHÈSE** : aucun clip normal lisible dans la référence) |

### Typographie observée

Hauteurs de capitales mesurées sur les pixels de glyphes : titre de fenêtre ≈ 11 px, libellé de bouton ≈ 10 px, en-tête de panneau ≈ 8–9 px, libellé courant ≈ 8 px, chiffres de règle ≈ 7–8 px. Cela correspond à des corps d’environ 15–16 px (titre), 13–14 px (boutons, corps), 11–12 px (en-têtes et texte secondaire), avec une graisse medium pour les en-têtes. La police CapCut n’est pas redistribuable ; voir [`TOKENS.md`](TOKENS.md#typographie).

## 2. Correspondance des zones — CapCut → code courant

| Zone de la référence | Propriétaire courant | Valeur actuelle observée | Écart |
|---|---|---|---|
| Fond de l’écran | `editing_studio_ui.rs` → `editing_studio_theme.rs` `STUDIO_CANVAS` + `editing_studio_editor_ui.rs` `PANEL_ALT` | `#0E1416` (nav) et `#141D1F` (corps) | teinte verte, plus sombre que `#141414` ; deux valeurs pour un même rôle |
| En-tête Studio | `editing_studio_ui.rs:97/118/176/208`, actions `:436-486` | titre 20 px, boutons par défaut, `Exporter la timeline` gris désactivé | pas de bande `#141414` dédiée ; boutons hétérogènes |
| Navigation des vues | `editing_studio_editor_ui.rs:443-559` | boutons pilule, actif `#1B4B40` + bord `ACCENT`, rayon 6 | pas d’onglets à soulignement ; accent vert `#109C80` |
| Sous-en-tête composition | `editing_studio_composition_ui.rs:166-260` | titre + boutons, statut `Enregistré` | pas de bande `#303030` ; statut petit et vert |
| Panneaux | `editing_studio_editor_ui.rs:16-24`, `editing_studio_composition_ui.rs:21-38`, `editing_studio_text_audio_ui.rs:14-19` | 3 familles de constantes proches mais distinctes (`#141D1F`, `#192325`, `#1F2729`…) | trois propriétaires de jetons, littéraux résiduels |
| Aperçu | `editing_studio_composition_ui.rs:942-1074` | panneau vert sombre, libellé `APERÇU DU MONTAGE` petit, lecteur noir | bord et fond à neutrer ; typographie à unifier |
| Barre d’outils timeline | **`editing_studio_rush_ui.rs:313`** (littéraux `:238-642`) | turquoise `#00BECA`, séparateurs `#404040`, texte `#BEBEBE`, rouge `#DB4948` | déjà proche de CapCut, mais hors fichiers autorisés → voir §6 |
| Règle | `editing_studio_composition_ui.rs:1774` | `#232323` + ticks `#B3C0BD` | à passer en `#292929` + `#979797` |
| Rangées / gouttière | `editing_studio_composition_ui.rs:1891`, `:2621` | `#262626`, sélection `#2F3839` | à passer en `#292929`, sélection `#2D2D2D`, gouttière `#2A2A2A` |
| Clips timeline | `editing_studio_composition_ui.rs:1891+` | vidéo `#303F41`, image `#4A3963`, texte `#1F5B44`, audio `#324656` | saturés ; à désaturer et unifier les en-têtes |
| Curseur | `editing_studio_composition_ui.rs` (playhead) / `editing_studio_text_audio_ui.rs` | blanc `#F5F5F5` (timeline), rouge `#E65E5E` (partition Texte & audio) | deux couleurs pour le même rôle |
| Panneaux Texte & audio | `editing_studio_text_audio_ui.rs:14-19`, `:301-470` | `#192325`, en-têtes `SCRIPT SOURCE` verts | à passer en `#262626` + bande `#303030` |
| Partition temporelle | `editing_studio_text_audio_ui.rs:1751-1943` | rangées `#262B2C`/`#222728`, clips `#187081`/`#1F644B`, rouge `#E65E5E` | à aligner sur les jetons timeline |

## 3. Contrôles visibles — vue Timeline (capture de référence)

Chaque ligne indique le libellé affiché, le propriétaire et l’état observé dans `baseline/timeline/editing-studio-timeline.png`.

### Coquille de l’application (hors périmètre modifiable)

| Contrôle | Propriétaire | État dans la capture |
|---|---|---|
| Menus `Fichier`, `Modifier`, `Affichage`, `Aide` | shell global (`src/app.rs`/barre de titre) | visibles, non modifiables dans cette tâche |
| Onglets `Espace · Studio de montage`, projet `Diagnostic natif — fixture synthétique`, `+`, `Studio de montage`, `Projets`, `Nouvelle production` | shell global | visibles ; accent vert global hors périmètre |
| Boutons de fenêtre | shell global | visibles, hors périmètre |

### En-tête Studio et navigation

| Contrôle | Propriétaire | État |
|---|---|---|
| `Studio de montage` | `editing_studio_ui.rs:97` (variante large) | visible |
| Sous-titre `Montage vidéo · Timeline` | `editing_studio_ui.rs:84-91` | visible |
| `Importer des médias` (menu) | `editing_studio_ui.rs:506-528` | visible |
| `Bibliothèque` | `editing_studio_ui.rs:488-504` | visible |
| `Exporter la timeline` | `editing_studio_ui.rs:530-570` | visible, désactivé (aucune révision rendue) |
| `Gérer les vues du Studio` (icône) | `editing_studio_editor_ui.rs:216-334` | visible |
| `Montage vidéo` | `editing_studio_editor_ui.rs:451-458` | visible |
| `Frame sélectionnée` | `:459-465` | visible |
| `Lecteur vidéo` | `:466-472` | visible |
| `Timeline` | `:473-479` | visible, sélectionné |
| `Texte & audio` | `:480-486` | visible |

### Sous-en-tête de composition

| Contrôle | Propriétaire | État |
|---|---|---|
| `Timeline de composition` | `editing_studio_composition_ui.rs:179` | visible |
| `Montage multi-assets` | `:180-190` | visible |
| `Enregistrer` | `:194` | visible, désactivé (aucune modification) |
| `▶ Rendre la vidéo` | `:203-228` | visible |
| `Enregistré` | `:231` | visible |
| `Médias` | `timeline_panel_commands` `:70-85` | visible |
| `Séquences` | `:86-100` | visible |
| `Inspecteur` | `:130-160` | visible |

### Aperçu et transport

| Contrôle | Propriétaire | État |
|---|---|---|
| `APERÇU DU MONTAGE` | `composition_ui.rs:942-960` | visible |
| `1920 × 1080` | `:950-960` | visible |
| `Agrandir` | `:961` | visible |
| `▶` (lecture) | `transport_controls` `:1033-1074` | visible |
| `⏹` (arrêt) | `:1047` | visible |
| Curseur de position | `:1050-1070` | visible |
| Timecode `00:09.000 / 00:16.000` | `:1055-1070` | visible |

### Timeline (barre d’outils, règle, rangée)

La barre d’outils est ordonnée de gauche à droite, sans groupe aligné à droite (23 contrôles mesurés) :

| Contrôle | Propriétaire | État |
|---|---|---|
| `＋` ajouter un média (menu fermé) | `editing_studio_rush_ui.rs:313` toolbar, menu `:238+` | visible |
| `＋ Calque` | idem | visible |
| Pointeur (flèche) | idem | visible, actif |
| Annuler | idem | icône visible, désactivée |
| Rétablir | idem | icône visible, désactivée |
| Couper au curseur (Ctrl+B) | idem `:387` | visible, désactivé |
| Supprimer | idem | visible, désactivé |
| Supprimer et raccorder | idem | visible, désactivé |
| Pas d’image ← (image précédente) | idem | visible, actif |
| Champ `9.000 s` | idem (DragValue 86 px) | visible |
| Pas d’image → (image suivante) | idem | visible, actif |
| Microphone | idem | visible, non actif |
| Aimantation | idem `:463-487` | visible, actif (turquoise) |
| Liaison | idem | visible, désactivée |
| Zoom − | idem `:513+` | visible, désactivé |
| Curseur de zoom | idem (Slider 86 px) | visible |
| Zoom + | idem | visible, actif |
| Ajuster (icône) | idem | visible, désactivé |
| Règle `00:00.000` … `00:15.000` | `composition_ui.rs:1774` | visible |
| Contrôles de piste : menu (trois traits), cadenas, œil, haut-parleur, `⋯`, puis libellé `Calque 1` | `composition_ui.rs:2621`, libellé `:1982-2005` | visibles |
| 4 clips typés (vidéo, image, texte, audio) | `composition_ui.rs:1891+` | visibles (fixture synthétique) |
| Curseur blanc | `composition_ui.rs` (playhead) | visible à 9 s |

## 4. Contrôles visibles — vue Texte & audio

### En-tête et panneaux

| Contrôle | Propriétaire | État |
|---|---|---|
| `Texte & audio` | `editing_studio_ui.rs:97` | visible |
| `Texte et audio — fixture` | `editing_studio_ui.rs:84-91` | visible |
| `Annuler`, `Rétablir`, `Enregistrer` | `editing_studio_text_audio_ui.rs:49-72` | visibles, désactivés |
| `▶ Rendre la vidéo` | `:74-88` | visible |
| `Enregistré` | `:89-96` | visible |
| Actions `Importer des médias`, `Bibliothèque`, `Exporter la timeline`, `Gérer les vues` | `editing_studio_ui.rs` / `editor_ui.rs` | visibles |
| Onglet `Texte & audio` actif | `editor_ui.rs:480-486` | visible |

### Script (panneau gauche)

| Contrôle | Propriétaire | État |
|---|---|---|
| `SCRIPT SOURCE` | `text_audio_ui.rs:307` | visible |
| Éditeur multiligne du script | `:317` | visible, avec le texte de fixture |
| `Passages` | `:325` | visible |
| `＋ Passage` | `:326` | visible |
| Ligne de passage `À revoir · Un détail change tout.` | `:330-377` | visible |
| Métadonnées `2.5-4 s · timing importé`, `détail · groupe fixture-group · 2.8–3.15 s`, `Groupe fixture-group · 1 mots` | `:380-440` | visibles |

### Aperçu et transport

| Contrôle | Propriétaire | État |
|---|---|---|
| `APERÇU DU MONTAGE`, `1920 × 1080`, `Agrandir` | `composition_ui.rs:942-961` | visibles |
| `▶`, `⏹`, position, `00:03.000 / 00:05.000` | `composition_ui.rs:1033-1074` | visibles |

### Inspecteur (panneau droit)

| Contrôle | Propriétaire | État |
|---|---|---|
| `INSPECTEUR` | `text_audio_ui.rs:462` | visible |
| `Compréhension` (repliable) | `:463` | visible, replié |
| `Texte & mouvement` | `:466` | visible, replié |
| `Son` | `:469` | visible, replié |
| `Revue` | `:470` | visible, replié |

### Partition temporelle

Mesures relevées dans `baseline/text-audio/editing-studio-text-audio.png` par balayage des pixels bruts : le contenu du canevas commence à x = 19, la règle mesure 22 px de haut (y ≈ 729–751), les rangées mesurent 24 px + 2 px d’espacement (y ≈ 753–933). La durée retenue par le code est `max(durée de composition, 10 s)` ; le canevas est donc étiré sur 10 s (`canvas_width = (10 × 78).clamp(largeur, 8000)`), soit un tick tous les 5 s : `0s` à x = 19 et `5s` à x = 971 (milieu), le tick `10s` tombant à x ≈ 1923, hors du panneau (bord droit x = 1911) et donc invisible.

| Contrôle | Propriétaire | État |
|---|---|---|
| `PARTITION TEMPORELLE` (accent) | `text_audio_ui.rs:1776` | visible |
| `Curseur · 3.000 s` (aligné à droite) | `:1790` | visible |
| Règle `0s` (x 19) et `5s` (x 971) | `timeline_panel` `:1806-1844` | visibles ; `10s` hors cadre |
| Rangée `Passages`, clip vert `Un détail change tout` de 2.5 s à 4 s (x 495–780) | `:1809`, `timeline_items` `:1951-1964` | visible |
| Rangée `Texte · narration` : libellé de rangée **occulté** par le clip teal `La bouteille semble ordinair` (28 car.) qui court de 0 s à 5 s (x 19–970) | `:1811`, `:1965-1997` | visible ; occlusion reproduite telle quelle |
| Rangée `Sous-titres`, clip teal `Regardez bien.` de 1.5 s à 5 s (x ≈ 301–970) | `:1812` | visible |
| Rangée `Texte graphique`, clip teal `Un détail change tout` de 2.5 s à 4 s (x ≈ 499–780) | `:1813` | visible |
| Rangées `Voix`, `Musique`, `Effets sonores` | `:1814-1816`, `:1998-2042` | visibles, vides dans la fixture |
| Aucun passage sélectionné (`Passage · id` absent) | `:1781-1787` | absent |
| Curseur rouge (230, 94, 94), 2 px, x 589–590, traversant les 7 rangées | `:1922-1928` | visible à 3.000 s (30 % du canevas de 10 s) |

## 5. Contrôles du code absents de la capture — justification

| Ensemble | Propriétaire | Raison de l’absence |
|---|---|---|
| Tiroir `Bibliothèque` (assets, rendus) | `editor_ui.rs:964+` | fermé par défaut ; s’ouvre par `Bibliothèque` |
| Menu `Gérer les vues du Studio` | `editor_ui.rs:216-334` | popup fermé |
| Modal `Planche de conception` | `editing_studio_design_ui.rs` | `design_board_open = false` dans les fixtures |
| Barre d’outils d’édition de texte complète (compréhension, mouvement, ombre, cadre, fond, décorations, clés) | `text_audio_ui.rs:475-1410` | sections repliées ; visibles après dépliage |
| Section `Son` (gain, fondus, ancrages, ducking) | `:1412-1654` | repliée |
| Section `Revue` (note, observations) | `:1656-1750` | repliée |
| Inspecteur Timeline (édition texte/image/audio, bornes, clés) | `composition_ui.rs:1076-1469` | replié par défaut ; ouvre par `Inspecteur` |
| Menus `＋ Importer` (image/vidéo/audio), `＋ Calque`, ajout de piste | `composition_ui.rs:777-807`, `rush_ui.rs` | menus fermés |
| Dialogue d’import, sélecteurs de fichiers | `composition_ui.rs` / `rush_ui.rs` | non ouverts dans la fixture |
| Mode plein écran de l’aperçu (`Agrandir`) | `composition_ui.rs:961` + `rush_ui.rs::preview_expanded` | état non activé |
| États d’erreur, chargement, sauvegarde | `composition_ui.rs:283-287`, `text_audio_ui.rs` | aucun déclenché dans la fixture |
| Disposition compacte (`< 920` / `< 1180` points) | `editor_ui.rs`, `text_audio_ui.rs:105` | capture à 1920 × 1028 |
| Surface WebView2 du lecteur | `editing_studio` player | pixels non capturés par le framebuffer egui |

## 6. Contrôles CapCut sans équivalent produit — écarts de périmètre

Ces éléments sont visibles dans la référence mais n’existent pas dans le produit. Ils ne sont **ni ajoutés, ni simulés** :

- rail de modules `Multimédia`, `Son`, `Texte`, `Stickers`, `Effets`, `Transitions`, `Légendes`, `Filtres`, `Ajustement`, `Modèles`, `Avatar IA` ;
- `Dreamina`, `EditPilot`, badge d’essai, `Partager`, bouton de disposition de l’espace ;
- bande de modules + en-têtes de panneaux fusionnée sur une seule ligne ;
- boutons `+` d’ajout de piste dans la gouttière, icônes de piste supplémentaires ;
- vignettes vidéo dans les clips, transitions et losanges d’images clés sur la rangée ;
- barre supérieure avec logo et menu CapCut.

La grammaire visuelle (surfaces, accent, typographie, densité, chrome) est reprise ; la structure fonctionnelle reste celle de Track Content.

## 7. Écart de périmètre de fichiers — à trancher

La barre d’outils visible de la timeline appartient à `editing_studio_rush_ui.rs::toolbar` (`:313`), fichier **hors** de la liste autorisée : il contient encore 12 littéraux (`#404040`, `#676767`, `#00BECA`, `#DA4948`, `#0DA68F`, `#F5F5F5`, `#BEBEBE`, `#525252`…). `editing_studio_render_ui.rs`, qui peint l’aperçu et la liste des rendus, en contient également 12 (`#0F1415`, `#374545`, `#A8B7B5`, `#192325`, `#364546`, `#1B4B40`…). En revanche, `editing_studio_composition_ui/animation.rs` est un sous-module du fichier autorisé `editing_studio_composition_ui.rs` : il a été migré avec son parent et ne contient plus aucun littéral (`grep "Color32::"` = 0).

Deux options, présentées sans décision implicite :

- **Option A (recommandée)** — étendre le périmètre à `editing_studio_rush_ui.rs` et `editing_studio_render_ui.rs` pour qu’ils consomment le même module de jetons. Coût : deux fichiers supplémentaires dans le diff, revue et build élargis ; bénéfice : une seule source de vérité et zéro littéral sur toute la surface Studio.
- **Option B (périmètre littéral)** — ne modifier que les six fichiers autorisés (plus le sous-module `animation.rs` de l’un d’eux). Coût : la barre d’outils conserve ses couleurs actuelles (turquoise `#00BECA` proche, séparateurs et texte neutres) et l’aperçu garde sa palette sombre d’origine ; l’écart est mesuré et documenté comme résiduel ; l’objectif « zéro littéral dans l’écran » n’est atteint que pour les fichiers autorisés.

La mise en œuvre de cette vague suit l’option B tant que l’utilisateur n’a pas approuvé A. Les captures de fidélité indiquent la barre d’outils et l’aperçu comme zones non unifiées.

## 8. Revue des maquettes générées — code et capture de référence

Les deux maquettes sont rendues de façon déterministe par [`render-studio-mockups.mjs`](render-studio-mockups.mjs) (sharp 0.35.2 + SVG, aucune génération d’image). Elles ont été comparées zone par zone au code Rust et aux captures de référence ; les écarts fonctionnels trouvés ont été corrigés avant cette version.

Corrections appliquées après la première revue :

| Défaut détecté | Source de vérité | Correction |
|---|---|---|
| Titre `Texte & audio` remplacé par un intitulé inventé | `editing_studio_ui.rs:97` (variante large) | titre rétabli à l’identique |
| `Médias`, `Séquences`, `Inspecteur` affichés dans la barre Texte & audio | `text_audio_ui.rs:22-96` : cette barre ne contient pas ces commandes | faux contrôles retirés |
| `Annuler`, `Rétablir` absents de la barre Texte & audio | `text_audio_ui.rs:49-72` | contrôles ajoutés, désactivés |
| Chevauchement `Enregistré` / `Médias` | mesure du baseline (statut à droite, commandes ensuite) | espacement aligné sur le baseline |
| Icônes inventées à droite de la barre d’outils (micro, S, 3D, 6D) | `rush_ui.rs:313-557` : tout est aligné à gauche | groupe inventé supprimé, ordre du code rétabli |
| Bouton texte `Ajuster` inventé | `rush_ui.rs` : icône « ajuster », pas de texte | bouton texte remplacé par l’icône |
| Règle de partition graduée toutes les secondes | `text_audio_ui.rs:1826` : `step = 5` | graduations `0s` / `5s` seulement |
| Clip narration démarrant à 0.85 s | fixture : `start_us = 0` | clip recollé à 0 s |
| Ordre des icônes de piste faux | `composition_ui.rs:2621` | ordre menu / cadenas / œil / haut-parleur / `⋯` / `Calque 1` |
| Barre de défilement de l’aperçu absente | `composition_ui.rs:942-1074` | barre ajoutée |
| Fond SVG transparent laissant des trous noirs | rendu | rectangle de fond racine ajouté |
| Icônes emoji colorées (`TW`, etc.) | rendu | tracés SVG monochromes |
| Bordure de sélection inventée sur le clip narration | capture : aucun passage sélectionné | bordure retirée |

Écarts visuels intentionnels (grammaire CapCut, sans changement de comportement) :

| Choix | Justification | Écart mesurable vs baseline |
|---|---|---|
| Onglets de vue à soulignement 2 px au lieu de pilules | grammaire d’onglets CapCut mesurée (`Multimédia`) | fond de pilule supprimé ; libellés et ordre inchangés |
| Bandeaux d’en-tête de panneau `#303030` sur une seule ligne | référence §1 | Δ luminance du bandeau par rapport à `#192325` |
| Clips désaturés avec bandeau de tête 3 px | référence (clips sombres, en-tête coloré) | teintes de remplissage changées, libellés et positions identiques |
| Curseur blanc dans la partition (au lieu du rouge du code) | un seul rôle de curseur, référence `#F5F5F5` | couleur seule ; position 3.000 s conservée |
| En-têtes de section en texte clair au lieu d’accent | hiérarchie CapCut (accent réservé aux actions) | couleur seule |
| Remplissage de progression turquoise dans le transport | accent CapCut | couleur seule |
| Bas des panneaux aligné dans les deux vues | grille de panneaux CapCut | Δ hauteur de panneau, aucun contrôle déplacé hors panneau |

Limites de cette revue :

- la maquette ne prouve pas le rendu egui réel (police, crénage, arrondis) ; la revue de fidélité §6 du skill s’applique après implémentation ;
- les états survol / focus / presse ne sont pas représentés ;
- la zone lecteur est noire dans les deux sources (framebuffer egui sans WebView2).

## 9. Limites de preuve

- Les captures sont des framebuffers egui : les pixels WebView2 du lecteur sont noirs et ne prouvent pas le rendu vidéo.
- La référence CapCut est une capture d’écran 1919 × 1032 à facteur d’échelle inconnu ; les tailles de police sont déduites des hauteurs de capitales (± 1 px).
- Les rayons, zones cliquables et états de survol ne sont pas mesurables sur une image fixe ; ils restent des hypothèses.
- La fixture ne déclenche ni erreur, ni chargement, ni sauvegarde, ni état compact.
- Le harnais ne rend pas la main immédiatement après l’écriture du PNG ; les captures sont horodatées et vérifiées une par une.
- La maquette est rendue avec Segoe UI (Windows) et Consolas pour les timecodes ; la police cible Inter n’est pas encore validée ni committée (voir [`TOKENS.md`](TOKENS.md#typographie)). Les métriques de la maquette ne préjugent donc pas du crénage egui final.
- Les mesures de la partition ont été refaites sur les pixels bruts du baseline (contenu x 19–1901, tick `5s` à x 971, curseur à x 589) ; une première lecture visuelle sur un agrandissement ×2 avait surestimé la position du curseur. Les valeurs du §4 sont celles du balayage brut.
- La barre d’outils de la timeline reste hors périmètre (option B du §7) : elle est peinte par `editing_studio_rush_ui.rs`, non modifié, et conserve ses couleurs actuelles.
