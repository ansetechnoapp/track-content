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
| Curseur de lecture | x ≈ 183 | ligne 1 px `#929292`–`#969696` (cœur ≈ `#939393`) de y 538 à 1007, poignée `#FFFFFF` distincte (y 523–537) | playhead — **mesure corrigée le 28 octobre : la lecture initiale `#F5F5F5` confondait poignée et trait ; `PLAYHEAD` implémenté vaut `#F5F5F5`, écart chiffré en §10.3 (G8), non corrigé** |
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

### Delta d’implémentation CapCut — 11 novembre 2026

Le tableau précédent décrit le bundle de baseline du 28 octobre. La capture CapCut complète de 1919 × 1032 et le [crop utilisateur](../studio-capcut-timeline-2026-10-26/reference/capcut-timeline.png) montrent la séquence `+ → pointeur avec chevron → Undo → Redo → Split → Delete left → Delete right → Delete → Marker`; le crop distingue aussi les séparateurs après « + » et le pointeur, sans séparateur entre Redo et Split. À droite du microphone, `Track Magnet → Auto Snapping → Linkage` avec chevron. Le « + » est gris clair avec un point cyan; les outils actifs ont un fond neutre échantillonné `#1B1B1C` sur la barre `#262626`. Les trois glyphes d’alignement sont distincts : deux clips raccordés, un clip accompagné de rayons d’aimantation et une chaîne. Les deux premiers outils ont des états séparés dans Track Content et démarrent actifs. L’effet Track Content — raccorder les suppressions sur la première piste seulement — reste une hypothèse à valider dans CapCut; la documentation confirme deux outils mais pas leur portée exacte. Auto Snapping aligne les déplacements et trims aux clips/playhead. La commande `Link` du Studio reste une association manuelle propre au produit, car sa parité avec `Linkage` n’a pas été vérifiée. Le crop confirme les glyphes et séparateurs, pas le contenu du menu du pointeur ou du chevron de liaison. Les boutons de frame et le champ de secondes du baseline Track Content ont été retirés de la barre timeline; le lecteur garde la navigation afin d’éviter un doublon absent du crop CapCut.

Les commandes Delete left/right et Marker sont présentes dans le code et visibles dans la capture post-build; le clic droit sur la règle est implémenté pour ajouter/supprimer un marqueur, sans validation interactive dans cette revue. Les nouvelles captures et leurs limites sont dans [`studio-capcut-parity-2026-11-11`](../studio-capcut-parity-2026-11-11/README.md). Les dimensions d’icône et d’hitbox estimées dans la capture restent des mesures visuelles; les guides CapCut trouvés n’établissent pas la sémantique exacte du ripple entre pistes.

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

## 7. Écart de périmètre de fichiers — décision historique du 28 octobre, résolue le 11 novembre

> Cette section décrit le choix de périmètre de l’audit visuel initial du 28 octobre. La vague CapCut du 11 novembre a ensuite étendu la correction à la barre de timeline.

La barre d’outils visible de la timeline appartient à `editing_studio_rush_ui.rs::toolbar` (`:313`), fichier **hors** de la liste autorisée : il contient encore 12 littéraux (`#404040`, `#676767`, `#00BECA`, `#DA4948`, `#0DA68F`, `#F5F5F5`, `#BEBEBE`, `#525252`…). `editing_studio_render_ui.rs`, qui peint l’aperçu et la liste des rendus, en contient également 12 (`#0F1415`, `#374545`, `#A8B7B5`, `#192325`, `#364546`, `#1B4B40`…). En revanche, `editing_studio_composition_ui/animation.rs` est un sous-module du fichier autorisé `editing_studio_composition_ui.rs` : il a été migré avec son parent et ne contient plus aucun littéral (`grep "Color32::"` = 0).

Deux options, présentées sans décision implicite :

- **Option A (recommandée)** — étendre le périmètre à `editing_studio_rush_ui.rs` et `editing_studio_render_ui.rs` pour qu’ils consomment le même module de jetons. Coût : deux fichiers supplémentaires dans le diff, revue et build élargis ; bénéfice : une seule source de vérité et zéro littéral sur toute la surface Studio.
- **Option B (périmètre littéral)** — ne modifier que les six fichiers autorisés (plus le sous-module `animation.rs` de l’un d’eux). Coût : la barre d’outils conserve ses couleurs actuelles (turquoise `#00BECA` proche, séparateurs et texte neutres) et l’aperçu garde sa palette sombre d’origine ; l’écart est mesuré et documenté comme résiduel ; l’objectif « zéro littéral dans l’écran » n’est atteint que pour les fichiers autorisés.

La première mise en œuvre suivait l’option B. Le 11 novembre, l’audit CapCut a retenu l’option A pour la barre de timeline : `editing_studio_rush_ui.rs` a été retouché avec les jetons et glyphes mesurés. Les panneaux de rendu mentionnés ici ne font pas partie de cette correction ciblée.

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
- Lors de la revue du 28 octobre, la barre de timeline restait hors périmètre (option B du §7). Cet écart a été traité dans la vague CapCut du 11 novembre; voir le delta de l’implémentation et les captures récentes ci-dessus.

## 10. Revue de fidélité après build

### 10.1 Sources et méthode

| Source | Fichier | Taille | SHA-256 |
|---|---|---|---|
| Maquette Timeline | [`timeline-restyle-1920x1028.png`](timeline-restyle-1920x1028.png) | 1920 × 1028 | `9f6fafe5c3ad8bdcf0772fc0df2e4273372e33202cf4160da31879831802d5b9` |
| Maquette Texte & audio | [`text-audio-restyle-1920x1028.png`](text-audio-restyle-1920x1028.png) | 1920 × 1028 | voir §2 |
| Build Timeline | [`after/timeline-2/editing-studio-timeline.png`](after/timeline-2/editing-studio-timeline.png) | 1920 × 1028 | voir capture |
| Build Texte & audio | [`after/text-audio/editing-studio-text-audio.png`](after/text-audio/editing-studio-text-audio.png) | 1920 × 1028 | voir capture |
| Référence CapCut | capture utilisateur du 28 octobre 2026 | 1919 × 1032 | `35cd937bcd20f2146b9de1b30246111d785c2074d4a94de4dafe0d29b4e93d65` |
| Référence CapCut, seconde copie | fichier joint à la présente session | 1919 × 1032 | `2cdf4d3da0ddec47f634eb26543426aa82183b678cc216dbacf885d19bf93b81` |

Les deux fichiers de référence sont **le même bitmap** : comparaison pixel à pixel sur 1 978 608 px, 0 pixel différent, delta de canal maximal 0. Les empreintes SHA-256 diffèrent uniquement par le ré-encodage PNG. Les mesures des deux revues portent donc sur les mêmes pixels et sont comparables.

Les deux captures du build proviennent du même exécutable diagnostique (`target/debug/track-content-desktop.exe`, SHA-256 `676d4046596f786b5f6c7857358dad52f4b4c53aa203edc5ebcabea78ae90217`), de la même fixture synthétique et de la même taille que les maquettes. Les couleurs sont lues sur les pixels bruts avec `sharp` (pas d’estimation visuelle) ; les rampes verticales et horizontales ont été balayées aux coordonnées indiquées. Les valeurs `L*` sont calculées avec la formule WCAG 2.1 (sRGB → luminance relative → L*).

**Provenance de la source testée** : `git diff e785711d..HEAD -- native/` est vide, donc les pixels d’`after/` décrivent bien le code de l’HEAD. Le binaire `target/debug` en place au moment de la revue (`85aeddd922c382b529c0c98d0bfe6b9f2d4894d6a1cba4be96078c3463609d4b`) ne porte **pas** la feature `gui-diagnostics` (0 occurrence de `--gui-snapshot` dans l’image binaire) et n’a pas pu être remplacé : `cargo build --features gui-diagnostics` échoue sur `failed to remove …track-content-desktop.exe (Access is denied)`. Une capture neuve reste à faire, mais elle ne peut pas infirmer les mesures ci-dessous, qui portent sur le rendu du code courant.

**Attention, cette preuve ne vaut que pour `e785711d`.** La copie de travail observée le 28 octobre à 04:15 contient **hors du périmètre autorisé** 7 fichiers modifiés non commités (`src/app.rs` ±28, `app/app_state.rs` +3, `app/editing_studio_rush_ui.rs` +87, `app/project_selector_ui.rs` +136, `app/shell_ui.rs` ±161, `editing_studio/player.rs` ±17, `editing_studio/player.html` ±4 ; **346 insertions / 90 suppressions**), dont `src/editing_studio/` (moteur) et des pages hors Studio, tous interdits sans accord explicite de l’utilisateur. Ces modifications ne viennent pas de cette vague et ne sont pas revues ici. Toute capture prise maintenant mélangerait les deux travaux, et le verdict « autres écrans identiques au pixel » ne se rapporte plus qu’à `e785711d`, pas à la copie de travail.

### 10.2 Correspondances mesurées — build contre maquette

Cette table prouve la **transcription** des jetons du thème vers le rendu, pas la fidélité à CapCut : la maquette a été rendue depuis ces mêmes jetons, donc une égalité build ↔ maquette y est circulaire par construction. Les rôles qui ont un vis-à-vis mesurable dans la référence (`APP_BG`, `STRIP`, `PANEL`, `CANVAS`, règle, soulignement d’onglet) sont **ΔL\* = 0,0** contre la référence, vérifié séparément. Les lignes clips, curseur et les verdicts sans colonne référence sont détaillés en §10.3 (G5, G7, G8).

| Élément | Zone échantillonnée | Build | Maquette | Verdict |
|---|---|---|---|---|
| Fond de l’écran Studio | (960, 120) Timeline et Texte & audio | `#141414` | `#141414` | conforme (`APP_BG`) |
| Barre d’onglets de vues | (100, 140) | `#303030` | `#303030` | conforme (`STRIP`) |
| Corps des panneaux latéraux | (100, 400) ; (120, 600) Texte & audio | `#262626` | `#262626` | conforme (`PANEL`) |
| Règle de timeline | (400, 700) | `#292929` | `#292929` | conforme (`CANVAS`, `RULER_HEIGHT = 24`) |
| Bandeau de tête des clips | balayage (x, 725) | vidéo `#00C1CD`, image `#9B84D6`, texte `#4FBF8F`, audio `#5B87A8` | mêmes valeurs | conforme aux jetons `CLIP_*_HEAD` |
| Corps des clips vidéo / image / audio | balayage (x, 760) | `#263A3E`, `#3A2F4D`, `#263A48` | mêmes valeurs | conforme aux jetons `CLIP_*_BODY` |
| Curseur | Timeline | `#F5F5F5` | `#F5F5F5` | conforme à la maquette, **pas à la référence** — voir G8 (`PLAYHEAD`) |
| Panneau Texte & audio | (1600, 660) | `#262626` | `#262626` | conforme |

### 10.3 Écarts mesurés

| # | Écart | Zone et mesure | Source | Verdict |
|---|---|---|---|---|
| G1 | **Fond de l’aperçu** : le build peint `CANVAS #292929`, la maquette et la référence peignent le lettrage en noir `#000000` | centre de l’aperçu (960, 400) : build `#292929`, maquette `#000000`, référence `#000000` (980, 200) — ΔRGB (41, 41, 41), ΔL* 16,5, contraste 1,44:1 | `editing_studio_composition_ui.rs:1009` (clip présent) et `:1029` (placeholder) | **Écart réel**, dans le périmètre, sans effet comportemental. Correction proposée : jeton `PLAYER_BG = #000000` et remplissage de `video_rect` avec ce jeton. |
| G2 | **Bande de composition à largeur du contenu** : le build s’arrête à x ≈ 783, la maquette et la référence ont une bande pleine largeur | Timeline y = 180 : build `#303030` de x 0 à 782 puis `#141414` jusqu’à 1919 ; maquette `#303030` pleine largeur ; largeur manquante 1 137 px, ΔRGB (19, 19, 19), ΔL* 13,7 | `editing_studio_composition_ui.rs:241-248` (`band_rect` construit depuis le contenu ±10 px) | **Écart réel**, dans le périmètre. Correction proposée : étendre `band_rect` à la largeur du panneau. |
| G3 | **En-tête de panneau d’aperçu sans bande `STRIP`** : la maquette réserve une bande `#303030` de 32 px pour `APERÇU DU MONTAGE` / `1920 × 1080` / `Agrandir` ; le build pose ces contrôles directement sur le panneau `#262626` | Timeline x = 1000 : build `#262626` dès y = 211 ; maquette `#303030` y = 199–230 puis `#262626` y = 231. Même schéma en Texte & audio (build panneau dès 211, maquette bande 199–230). Δ hauteur 32 px, ΔL* 4,7 entre `#303030` et `#262626` | `editing_studio_composition_ui.rs` `preview_panel`, en-tête rendu dans `ui.horizontal` (lignes 962-979) sans fond `STRIP` ; vue Texte & audio : équivalent dans `editing_studio_text_audio_ui.rs` | **Écart de grammaire** entre la maquette et le build ; aucun contrôle déplacé ou ajouté. Correction proposée : peindre une bande `STRIP` de `STRIP_HEIGHT` derrière la ligne d’en-tête. |
| G4 | **Fond de la timeline sous la barre d’outils et sous les pistes** : build `CANVAS #292929`, maquette `PANEL #262626` | Timeline (1600, 660) : build `#292929`, maquette `#262626` ; zone vide sous les pistes (960, 900) : build `#292929`, maquette `#262626` — ΔRGB (3, 3, 3), ΔL* 1,4 | `editing_studio_composition_ui.rs:1605` (`panel_painter.rect_filled(..., CANVAS)`) | **Écart de jeton** confirmé **contre la référence**, et non plus seulement contre la maquette : dans la référence, la zone sous les pistes (y 825→1030, ligne uniforme sur x 500→1900) est à `#262626` (`PANEL`), alors que le build y peint `#292929` (`CANVAS`). Il recoupe l’option B : les contrôles de la barre d’outils restent hors périmètre. Correction à trancher avec l’option A/B ; pas de correction partielle silencieuse. |
| G5 | **Couleur du corps du clip texte dans la maquette** : la maquette utilise `#204653` (teinte du clip audio), le build utilise `#213B31` (`CLIP_TEXT_BODY`) | balayage y = 760 : build `#213B31`, maquette `#204653` — ΔRGB (1, 11, 34), ΔL* 5,0 | maquette : `render-studio-mockups.mjs` `clipText: "#204653"` ; build : `CLIP_TEXT_BODY` | **Erreur de maquette**, pas du build. Le build est conforme aux jetons ; la maquette doit être corrigée ou annotée. |
| G6 | **Rythme vertical des bandes** : build 41 px (titre), 42 px (onglets), 45 px (composition) ; maquette 44 / 32 / 38 px ; haut de l’aperçu 211 px (build) vs 231 px (maquette) | rampes verticales x = 100 et x = 1000, 1920 × 1028 | maquette : `STRIP_HEIGHT = 32` ; build : mise en page egui existante | **Limite de maquette** : la référence ne mesure pas la rangée d’onglets de vues du Studio ; le `STRIP_HEIGHT` de 32 px est une valeur mesurée de la règle/barre d’outils, pas une hauteur imposée aux rangées du Studio. Écart géométrique à documenter, pas un défaut prouvé du build. |
| G7 | **Gouttière de piste** : build `#2D2D2D` (`ROW_SELECTED`), maquette `#2A2A2A` (`GUTTER`) | (100, 760) | `editing_studio_composition_ui.rs` rangée sélectionnée ; maquette sans sélection de piste | **Différence d’état**, pas un écart de jeton : la maquette ne représente pas la piste active. |
| G8 | **Curseur de lecture — seul écart à la référence qui touche un jeton du thème.** §1 écrivait « Curseur de lecture x ≈ 183 — `#F5F5F5` (ligne 1 px) » : mesure reprise sur les pixels bruts, la **ligne** fait 1 px et `#929292`→`#969696` (cœur ≈ `#939393`) de y 538 à y 1007, et le blanc mesuré à cet endroit est la **poignée** (y 523–537, cœur `#FFFFFF`). `PLAYHEAD` a donc été déduit d’une confusion entre poignée et trait | Référence x 182–183 ; build x 1147–1148 : poignée `#F5F5F5` y 688–695 puis **trait rendu sur 2 colonnes en `#C2C2C2`** (jeton `#F5F5F5` à 75 % de couverture, stroke 1,5 px posé sur une demi‑pixel), y 696→807 seulement. **ΔL\* +35,7 au niveau du jeton, +17,5 au niveau du pixel rendu, Δlargeur +1 px** | jeton `editing_studio_theme.rs:25` ; tracé `editing_studio_composition_ui.rs:1837` et `:2534` (1,5 px), `editing_studio_text_audio_ui.rs:1932` (2 px) ; poignées `…composition_ui.rs:1845` | **Écart réel contre la référence**, dans le périmètre et sans effet comportemental. Correction : `PLAYHEAD = #939393` et stroke aligné sur un pixel entier. Le contraste du trait sur la toile passe de 13,34:1 à **4,74:1** (seuil non textuel 3:1 respecté, le jeton n’est pas du texte de statut). Non corrigé ici : changement de couleur rendu, donc reconstruction + recapture (voir §10.6‑5) |
| G9 | **Pouce de défilement hors jeton** : le build peint une bande `#676767` de 5 px (y 822–826, x 14→1905, extrémités arrondies) que ni la référence ni la maquette ne contiennent | Build `after/timeline-2` y 822–826 ; **même bande déjà présente dans `baseline/` à y 824–828** (décalage de 2 px dû à la mise en page), absente des deux captures Texte & audio ; référence : 0 ligne de plus de 800 px dans la plage `#55`–`#85`, couloir sous les pistes uniforme `#262626` | Aucune constante de `editing_studio_theme.rs` ne vaut `#676767`. La teinte est produite par le rendu interne de la barre de défilement d’egui (`…/egui-0.33.3/src/containers/scroll_area.rs:1421‑1441` : `handle_color` = `widgets.noninteractive` puis `gamma_multiply(handle_opacity)`), chemin que le grep `Color32::` ne peut pas couvrir. Attribution exacte de la valeur non établie | **Non régression : la bande préexiste à la vague**, aucune couleur n’a été introduite par le thème. Écart de fidélité à la référence quand même (CapCut ne montre pas de barre de défilement posée). Corriger passe par `style.spacing.scroll` (couleur/opacités) dans `apply_visuals`, pas par un simple jeton ; à décider, pas de correction silencieuse |

### 10.4 Non-régression vérifiée

- **Chrome de l’application au‑dessus du Studio : identique au bit près.** Diff pixel `baseline/` ↔ `after/` sur les deux vues, seuil 0 : **delta de canal maximal 0 sur y 0–77** (barre de titre + rangée d’onglets), et le premier pixel modifié est exactement à **y = 78**, première ligne peinte par l’écran Studio. Mesure reprise sur les deux captures « après » (`after/timeline` et `after/timeline-2`) avec le même résultat. Le thème et les polices ne débordent pas de l’écran ; c’est la preuve rendue du cloisonnement vérifié en source par `apply_visuals(ui.style_mut(), …)`.
- **Autres écrans** : capture Accueil 1920 × 1032 avant vague (`baseline/90-other-screen-accueil-1920x1032-before.png`) et après vague ([`../studio-capcut-visual-language-2026-10-28/post-build/90-other-screen-accueil-1920x1032-after.png`](../studio-capcut-visual-language-2026-10-28/post-build/90-other-screen-accueil-1920x1032-after.png)) **identiques octet pour octet** : même SHA-256 `8ebefa537dbe0dd1d3ea35ead07c9acdc7664d396213677ee72f4d974235f395`, 0 pixel différent sur 1 981 440, delta de canal maximal 0. Le protocole, les états et les limites sont détaillés dans [`post-build/README.md`](../studio-capcut-visual-language-2026-10-28/post-build/README.md). La visite du Studio avant la capture post-vague prouve que les polices et le style du Studio ne persistent pas hors de l’écran.
- **Propriétaire unique des couleurs** : `grep -n "Color32::"` sur les six fichiers de l’écran (`editing_studio_ui.rs`, `editing_studio_editor_ui.rs`, `editing_studio_composition_ui.rs`, `editing_studio_composition_ui/animation.rs`, `editing_studio_text_audio_ui.rs`, `editing_studio_design_ui.rs`) → **0 résultat**. Les 43 constructions de couleurs sont dans `editing_studio_theme.rs`.
- **Périmètre** : `git diff --stat cd87b507..e785711d` sur les six fichiers + `animation.rs` → **7 fichiers, +767 / −458**. `git diff cd87b507..e785711d -- native/track-content-desktop/src/ui_theme.rs` → **vide**.
- **Build et tests** : vérifiés verts après la vague le 28 octobre 2026 — `cargo build` réussi, `cargo test` : **542 réussis, 0 échec, 3 ignorés**, sans test existant adapté. Aucun code n’a changé depuis cette vérification. La reconstruction courante n’est pas relancée ici : l’exécutable `target/debug/track-content-desktop.exe` est verrouillé par la fenêtre live ouverte (PID 38264).
- **Contraste** : le test `studio_text_contrast_meets_aa` couvre 9 paires, toutes ≥ 4,5:1, y compris `ON_ACCENT #06282B` sur `ACCENT #00C1CD` (7,06:1). Aucune paire de texte de statut n’est en dessous du seuil.

### 10.5 Défauts de maquette et limites restantes

- La maquette Timeline peint le corps du clip texte en `#204653` au lieu de `#213B31` (G5) ; la maquette doit être corrigée avant toute nouvelle comparaison automatique.
- Les hauteurs de bandes de la maquette (32/38 px) sont des approximations `STRIP_HEIGHT`, pas des mesures de la rangée d’onglets du Studio (G6). Le build suit la mise en page egui existante ; aucun contrôle n’a été déplacé.
- **La capture de référence a une timeline vide.** Balayage du couloir de pistes (x 124→1469, y 490→1031) : **0 course horizontale cyan (`#00C1CD` ± tolérance) de plus de 3 px**, et 0 pixel exactement `#9B84D6`, `#4FBF8F` ou `#5B87A8`. Les seules présences cyan de la référence sont hors couloir : marque de 4 × 6 px dans la gouttière (x 34–39, y 492–497) et une grille de vignettes à droite (x 1521→1610, y 501→513, sur fond `#1B1B1C`). **Les jetons `CLIP_*`, `PARTITION_*`, `KEYFRAME_*`, `RADIUS_CLIP` et `ROW_SELECTED` n’ont donc aucun vis‑à‑vis mesurable dans la référence** et restent des hypothèses, comme l’annonce déjà `TOKENS.md` §1. Les lignes « conforme aux jetons `CLIP_*` » du §10.2 mesurent le build contre la maquette, et la maquette est rendue depuis ces jetons : elles ne peuvent pas conclure à une fidélité CapCut.
- Les états survol, focus, pressé, sélectionné et compact ne sont pas représentés dans les maquettes ; la revue ne les couvre pas, et `HOVER`, `ACTIVE`, `INPUT_BG` restent invérifiés sur image fixe.
- Les pixels WebView2 du lecteur sont absents du framebuffer egui ; G1 porte sur le lettrage peint par egui, pas sur la vidéo qui sera composée par la WebView.
- La police cible Inter n’est pas chargée : le build et la maquette utilisent Segoe UI / Consolas en interim. Les métriques de glyphes ne préjugent pas du rendu final avec Inter.
- Aucune capture avant/après n’existe pour les écrans autres qu’Accueil ; leur non-régression repose sur l’isolation structurelle (aucun fichier hors périmètre modifié, `ui_theme.rs` vide, styles d’`Ui` scopés, familles de police seulement ajoutées).
- **Dans le Studio lui‑même, seules les vues Timeline et Texte & audio ont une paire avant/après.** Les vues `FrameReview`, `VideoReview`, l’onglet Rendus, le modal de planche, les menus déroulants et la disposition compacte n’ont été capturés ni avant ni après : leur rendu après vague n’est pas observé, et aucun verdict de non‑régression ne les couvre.

### 10.6 Décisions ouvertes

1. **Police** : valider ou refuser l’ajout du fichier Inter (OFL 1.1) avant tout commit d’asset. En attendant, Segoe UI / Consolas restent utilisés.
2. **Périmètre option A / option B** (§7) : l’option B est appliquée. L’option A étendrait le périmètre à `editing_studio_rush_ui.rs` et `editing_studio_render_ui.rs` (24 littéraux résiduels) pour unifier la barre d’outils et l’aperçu ; elle requiert l’accord explicite de l’utilisateur.
3. **Corrections G1–G3** : elles sont dans le périmètre autorisé et ne changent aucun comportement, mais nécessitent une reconstruction et une nouvelle capture. La fenêtre live ouverte verrouille l’exécutable ; il faut la fermer ou autoriser son redémarrage avant la reconstruction.
4. **G4** : dépend de l’option A/B ; ne pas corriger partiellement sans décision.
5. **G8 (curseur)** : seul écart mesuré qui touche un jeton issu de la référence. Deux options, à trancher, sans correction silencieuse. (a) laisser `PLAYHEAD = #F5F5F5` — coût : le trait reste 35,7 points de L\* au‑dessus de CapCut et 1 px plus large, et l’écart est documenté comme résiduel ; (b) passer à `PLAYHEAD = #939393` et poser le stroke sur un pixel entier — coût : une reconstruction, une recapture et un second contrôle du contraste (4,74:1 sur la toile, au‑dessus du seuil 3:1 non textuel ; le jeton ne porte pas de texte de statut, donc le contrat 4 n’est pas engagé). La mesure qui avait produit `#F5F5F5` en §1 confondait poignée et trait : la poignée `#FFFFFF` et la ligne `#939393` sont deux éléments distincts de la référence.
6. **G9 (bande `#676767`)** : deux options, sans correction silencieuse. (a) assumer la barre de défilement peinte par egui telle quelle — coût : un écart visuel résiduel contre la référence, mais aucune régression (la bande est déjà dans `baseline/`) ; (b) régler `style.spacing.scroll` dans `apply_visuals` (couleur, opacités, épaisseur) — coût : quelques lignes dans `editing_studio_theme.rs`, une reconstruction, et un contrôle visuel des quatre surfaces de défilement du Studio, y compris celles qui n’ont pas de paire avant/après.
7. **Capture neuve** : les écarts ci‑dessus sont mesurés sur `after/`, qui provient du binaire diagnostique du code de l’HEAD (`git diff e785711d..HEAD -- native/` vide). Une recapture n’apporte pas de preuve nouvelle sur les couleurs, mais reste nécessaire pour valider toute correction G1–G3, G8, G9.

## 11. Mise à jour après implémentation — 11 novembre 2026

Cette section remplace les décisions ouvertes de §10.6 qui portaient sur le build et le périmètre du 28 octobre. Elle n’efface pas leur historique ni ne transforme les captures synthétiques en validation interactive.

- **G8 — playhead : corrigé.** `PLAYHEAD = #939393`, trait d’un pixel aligné aux pixels physiques; la poignée supérieure reste distincte en `#FFFFFF`. Timeline et Montage vidéo partagent le rendu. Les captures post-build sont dans [le dossier de parité](../studio-capcut-parity-2026-11-11/README.md).
- **G9 — mini-navigateur : origine identifiée et corrigée à l’échelle ajustée.** La bande `#676767` vient de `editing_studio_rush_ui::navigation`, le navigateur de fenêtre temporelle de la timeline, pas d’une barre egui accidentelle. Il est masqué lorsque le zoom montre toute la durée et réapparaît après zoom dans une portion.
- **Transport :** timecode à gauche, Lecture centrée, pas d’image autour du centre, curseur de lecture et plein écran à droite. La durée complète reste affichée en compact si le contrôle laisse au moins 48 px de curseur; à très petite largeur le libellé revient au temps courant.
- **Colonnes larges :** les panneaux par défaut visent Médias 34 %, Inspecteur 31 % et aperçu dans l’espace restant, avec plafonds latéraux de 720 px. Sur la capture diagnostique 1920 px, le rendu mesure environ 642 / 654 / 587 px contre 647 / 645 / 595 px sur CapCut.
- **Barre timeline :** icônes dessinées à environ 16 px dans des cibles 28 × 28 px; neutres `#C9C9C9`, états actifs `#00C1CD`. Les commandes déjà reliées restent en place. La session CapCut directe n’a pas servi à tester les clics.
- **Commandes côté/repères :** Delete left/right et Add marker sont reliés au modèle de composition; les marqueurs sont persistés et rendus dans la règle et sur les pistes. La logique ripple des coupes et les cas de clips liés restent à comparer à CapCut.
- **Responsive :** le dock global Projets se replie à la première entrée du Studio à toutes les largeurs; son bouton le rouvre manuellement. S’il est rouvert puis que la fenêtre devient étroite, les seuils de 1180 px sans dock droit et 1510 px avec dock droit le replient. Montage vidéo et Timeline passent aux onglets compacts sous 1180 px; Timeline garde la timeline visible.
- **Timeline dédiée :** ratio par défaut 0,52, plafond 540 px; rangées plafonnées à 84 px et espace libre conservé sous les pistes en grand format.
- **Montage vidéo :** en grand format, la timeline prend environ 56 % de la hauteur utile (plafond 540 px), donnant une séparation à y≈484 sur la capture 1920 × 1028, proche du y=491 CapCut.
- **Limites :** les captures restent des diagnostics synthétiques (`fixtureRevisionUnchanged: true`); `actionParityTested: false` et `releasePackageTested: false`. Le framebuffer ne mesure pas l’image décodée par WebView2. La forme exacte des icônes et les comportements interactifs n’ont pas été contrôlés dans une session CapCut directe.
