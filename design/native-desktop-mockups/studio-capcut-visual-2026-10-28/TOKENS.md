# Studio de montage — jetons mesurés et spécification d’implémentation — 28 octobre 2026

Ce document fixe la source unique de vérité visuelle du Studio. Chaque valeur est soit mesurée dans la capture CapCut de référence (voir [`INVENTORY.md`](INVENTORY.md#1-référence-capcut--valeurs-mesurées)), soit une **HYPOTHÈSE** explicitement marquée, soit un **écart d’accessibilité** motivé et mesuré.

## 1. Palette cible

| Jeton | Valeur | Statut | Rôle et usage |
|---|---|---|---|
| `APP_BG` | `#141414` | mesuré (barre du haut) | fond de l’écran Studio, gouttières entre panneaux |
| `STRIP` | `#303030` | mesuré (bande modules/en-têtes) | barre d’onglets de vues, en-têtes de panneaux |
| `PANEL` | `#262626` | mesuré | corps des panneaux, barre d’outils de timeline |
| `PANEL_RAISED` | `#3B3B3B` | mesuré (tuiles médias) | cartes, boutons secondaires, champs de sélection |
| `CANVAS` | `#292929` | mesuré | canvas de timeline, règle |
| `GUTTER` | `#2A2A2A` | mesuré | colonne des contrôles de piste |
| `ROW_SELECTED` | `#2D2D2D` | mesuré | rangée de piste sélectionnée |
| `SEPARATOR` | `#404040` | mesuré | traits 1 px, contours de panneaux et de champs |
| `HOVER` | `#3A3A3A` | HYPOTHÈSE (proche de `#3B3B3B` mesuré) | survol des contrôles |
| `ACTIVE` | `#404040` | HYPOTHÈSE (= séparateur mesuré) | contrôle enfoncé / actif |
| `INPUT_BG` | `#1C1C1C` | HYPOTHÈSE | champs de saisie et zones éditables |
| `ACCENT` | `#00C1CD` | mesuré | onglet actif, curseur de focus, actions primaires, têtes de clip |
| `ACCENT_HOVER` | `#22CFDA` | HYPOTHÈSE (éclaircissement de 12 %) | survol de l’accent |
| `TEXT` | `#E0E5E5` | mesuré | texte primaire |
| `TEXT_MUTED` | `#9C9C9C` | mesuré `#979797` + écart d’accessibilité | texte secondaire ; voir §2 |
| `TEXT_DISABLED` | `#6E6E6E` | HYPOTHÈSE | texte désactivé (exempt de contraste AA) |
| `TEXT_ICON` | `#C9C9C9` | mesuré | icônes neutres |
| `ON_ACCENT` | `#06282B` | écart d’accessibilité | encre sur fond turquoise ; voir §3 |
| `ERROR` | `#ED917A` | conservé (déjà utilisé, 6,44:1 sur `#262626`) | erreurs et statuts bloquants |
| `WARNING` | `#D0A964` | conservé (couleur d’avertissement déjà présente dans la vue de conception) | avertissements non bloquants |
| `PLAYHEAD` | `#939393` | mesuré ; implémenté le 11 novembre comme trait de 1 px, aligné à la grille de pixels | trait du curseur de lecture |
| `PLAYHEAD_HANDLE` | `#FFFFFF` | mesuré (poignée, distincte du trait) | poignée supérieure du curseur de lecture |
| `GRID` | `#343434` | HYPOTHÈSE | lignes de repère de la timeline |
| `BACKDROP` | `from_black_alpha(132)` | conservé (voile de modale existant) | arrière-plan des modales du Studio |
| `TEXTURE_TINT` | `#FFFFFF` | neutre technique | teinte des textures d’image (aucune altération) |
| `COMMENT_OPEN` | `#EEB94D` | conservé | ancre de commentaire ouverte |
| `COMMENT_TO_VERIFY` | `#73B4EC` | conservé (`#[allow(dead_code)]` : timeline de revue non branchée) | ancre à vérifier |
| `COMMENT_RESOLVED` | `#5BA47E` | conservé (`#[allow(dead_code)]`) | ancre résolue |

Deux valeurs de la cible sont **dérivées** par le helper `alpha()` plutôt que déclarées comme constantes, pour ne pas multiplier les littéraux : `ACCENT_MUTED = alpha(ACCENT, 41)` (sélection des cartes de conception) et `DROP_TARGET = alpha(ACCENT, 38)` (zone cible de dépôt). `DANGER_ICON` n’a pas été retenu : aucun site du périmètre ne dessine d’icône destructive (la barre d’outils qui en contient reste hors périmètre, voir §6).

Aucune autre couleur ne doit être déclarée dans les fichiers de l’écran. Les couleurs de type de clip restent des jetons :

| Jeton | Corps | Tête (bande 3 px) | Statut |
|---|---|---|---|
| `CLIP_VIDEO_BODY` / `CLIP_VIDEO_HEAD` | `#263A3E` | `#00C1CD` (= `ACCENT`) | HYPOTHÈSE (hue conservée, saturation réduite) |
| `CLIP_IMAGE_BODY` / `CLIP_IMAGE_HEAD` | `#3A2F4D` | `#9B84D6` | HYPOTHÈSE |
| `CLIP_TEXT_BODY` / `CLIP_TEXT_HEAD` | `#213B31` | `#4FBF8F` | HYPOTHÈSE |
| `CLIP_AUDIO_BODY` / `CLIP_AUDIO_HEAD` | `#263A48` | `#5B87A8` | HYPOTHÈSE |

Jetons secondaires ajoutés par l’implémentation (aucun n’introduit de contrôle) :

| Jeton | Valeur | Rôle |
|---|---|---|
| `PARTITION_VOICE_BODY` | `#3A4032` | rangée de narration de la partition temporelle |
| `PARTITION_MUSIC_BODY` | `#332F42` | rangée musique |
| `PARTITION_EFFECT_BODY` | `#3E332C` | rangée effet |
| `KEYFRAME_POSITION` | `#4CCDC5` | courbe/carré de position |
| `KEYFRAME_SCALE` | `#7EB5FF` | courbe/carré d’échelle |
| `KEYFRAME_ROTATION` | `#C490FF` | courbe/carré de rotation |
| `KEYFRAME_OPACITY` | `#F1C065` | courbe/carré d’opacité |

## 2. Contraste — mesuré, pas supposé

Formule WCAG 2.1 (luminance relative). Seuils : 4,5:1 pour le texte courant, 3:1 pour le texte large.

| Avant-plan | Fond | Ratio | Verdict |
|---|---|---|---|
| `#E0E5E5` | `#262626` | 11,90:1 | conforme |
| `#E0E5E5` | `#303030` | 10,38:1 | conforme |
| `#9C9C9C` | `#262626` | 5,51:1 | conforme |
| `#9C9C9C` | `#303030` | 4,81:1 | conforme |
| `#9C9C9C` | `#292929` | 5,30:1 | conforme |
| `#00C1CD` | `#262626` | 6,85:1 | conforme |
| `#00C1CD` | `#303030` | 5,98:1 | conforme |
| `#00C1CD` | `#292929` | 6,59:1 | conforme |
| `#F5F5F5` | `#292929` | 13,34:1 | conforme |
| `#ED917A` | `#262626` | 6,44:1 | conforme |
| `#D0A964` | `#262626` | 6,88:1 | conforme |
| `#E0E5E5` | `#3B3B3B` | 8,81:1 | conforme |
| `#9C9C9C` | `#3B3B3B` | 4,08:1 | **sous AA** — aucun texte `TEXT_MUTED` n’est posé sur `PANEL_RAISED` (vérifié : seul le fond de carte sélectionnée de la planche utilise `PANEL_RAISED`) |
| `#06282B` | `#00C1CD` | 7,06:1 | conforme |
| `#FFFFFF` | `#00C1CD` | 2,21:1 | **échec AA** — voir §3 |
| `#6E6E6E` | `#262626` | 2,97:1 | désactivé, exempt |

Ces ratios sont calculés avec la formule WCAG 2.1 et vérifiés par le test `studio_text_contrast_meets_aa`, qui assert les neuf paires de texte effectivement rendues : `TEXT`/`PANEL`, `TEXT`/`STRIP`, `TEXT_MUTED`/`PANEL`, `TEXT_MUTED`/`STRIP`, `TEXT_MUTED`/`CANVAS`, `ACCENT`/`PANEL`, `ON_ACCENT`/`ACCENT`, `ERROR`/`PANEL`, `PLAYHEAD`/`CANVAS`.

`#979797` mesuré dans CapCut donne 4,52:1 sur `#303030`, soit une marge quasi nulle. `TEXT_MUTED` est donc relevé à `#9C9C9C` (+5 sur chaque canal) pour conserver ≥ 4,68:1 sur la bande. Écart assumé et chiffré par rapport à la référence.

## 3. Conflit visuel / accessibilité — texte sur accent

La référence CapCut affiche **Exporter** en blanc sur turquoise. Mesure : `#FFFFFF` sur `#00C1CD` = **2,21:1**, sous le seuil AA de 4,5:1.

- **Option A (appliquée)** — encre `#06282B` sur `#00C1CD` : 7,06:1. Le bouton garde la forme, la taille et le poids de la référence ; seule l’encre change. Écart quantifié : Δ luminance du texte, blanc → encre sombre.
- **Option B (non appliquée)** — texte blanc comme CapCut : fidélité chromatique maximale, non-conformité AA sur le libellé de l’action primaire.

Aucune autre zone n’est concernée : les libellés de statut utilisent `TEXT_MUTED` ou `TEXT` sur `PANEL`/`STRIP`, tous conformes.

## 4. Typographie

### Décision proposée

- Police cible : **Inter** (SIL Open Font License 1.1, provenance `https://github.com/rsms/inter`), chargée via `FontDefinitions`.
- Raison : grotesque neutre à grande hauteur d’x, chiffres tabulaires disponibles, licence compatible avec la redistribution, rendu dense proche de la référence sans copier la police CapCut.
- Graisses : Regular 400 pour le corps, SemiBold 600 pour les titres de panneaux et le titre de l’écran. Inter Variable permet les deux axes avec un seul fichier.

**Aucun fichier de police n’est commité dans cette vague.** Conformément à la consigne, le fichier `assets/fonts/InterVariable.ttf` ne sera ajouté qu’après validation explicite. En attendant, le chargeur utilise la police système **Segoe UI** (provenance `C:\Windows\Fonts\segoeui.ttf`, licence Microsoft liée à Windows, non redistribuée) et retombe sur la police egui si le fichier est absent. Le rendu de validation emploie Segoe UI ; l’écart avec Inter est limité à la forme des glyphes, pas aux tailles ni aux couleurs.

### Implémentation retenue — familles nommées, écrans hors Studio inchangés

`install_fonts(ctx)` enregistre trois familles nommées et **ne modifie pas** les familles par défaut `Proportional`/`Monospace` d’egui ; les autres écrans conservent donc leurs métriques d’origine :

| Famille | Contenu | Repli |
|---|---|---|
| `studio-ui` | Inter si présent, sinon Segoe UI | polices egui par défaut |
| `studio-bold` | `segoeuib.ttf` (Segoe UI Bold) ; Inter dans une vague ultérieure | famille par défaut (rendu « strong » d’egui) |
| `studio-mono` | `consola.ttf` (Consolas) pour les timecodes | monospace egui (Hack) |

L’installation est gardée par les ids `track-content-studio-fonts` et `track-content-studio-fonts-bound` dans `ctx.data` ; `apply_visuals` affecte `style.text_styles` aux familles nommées pour l’Ui du Studio uniquement.

**Détail vérifié à l’exécution :** `Context::set_fonts` n’active les familles qu’au pass suivant. Le premier pass du Studio référence donc les familles d’egui (`Proportional`/`Monospace`) via les helpers `ui_font(ctx, taille)`, `bold_font(ctx, taille)`, `mono_font(ctx, taille)`, puis bascule sur les familles nommées dès que `fonts_bound(ctx)` les voit liées. Sans ce repli, la capture a reproduit un panic epaint réel (`FontFamily::Name("studio-bold") is not bound to any fonts`), corrigé avant la revue de fidélité. Les tailles et les couleurs ne changent pas ; seul le pass d’installation (imperceptible, < 1 frame) utilise la police par défaut.

Chemins essayés dans l’ordre, sans échec bloquant :

1. `assets/fonts/InterVariable.ttf` relatif à l’exécutable, puis au répertoire courant (si validé et présent) ;
2. `%WINDIR%\Fonts\segoeui.ttf`, `segoeuib.ttf`, `consola.ttf` (interim) ;
3. polices egui par défaut (dernier recours).

### Échelle et usages

| Jeton de texte | Taille | Graisse / famille | Usage |
|---|---|---|---|
| `TEXT_TITLE` | 15,0 | `studio-bold` | titre `Studio de montage` |
| `TEXT_PANEL_TITLE` | 12,5 | `studio-bold` | `SCRIPT SOURCE`, `INSPECTEUR`, `PARTITION TEMPORELLE`, `PISTES`, en-têtes de panneaux |
| `TEXT_BODY` | 13,0 | `studio-ui` | libellés, contenus, boutons, textes vides |
| `TEXT_SMALL` | 11,0 | `studio-ui` | métadonnées, sous-titres, statuts, libellés de clips |
| `TEXT_MONO` | 11,0 | `studio-mono` | timecodes, graduations de règle |

Les timecodes utilisent la famille `studio-mono` (Consolas en interim), qui offre des chiffres tabulaires ; aucun chiffre ne doit « sauter » quand le temps défile. Inter n’étant pas monospace et egui n’exposant pas les fonctionnalités OpenType de chiffres tabulaires, la famille mono reste la solution mesurable pour les timecodes. egui n’expose pas l’interlettrage (tracking) : l’effet CapCut est obtenu par la graisse, la taille et l’alignement.

## 5. Géométrie

| Jeton | Valeur | Statut | Usage |
|---|---|---|---|
| `RADIUS_PANEL` | 4 | HYPOTHÈSE | panneaux, cadre d’aperçu, bandes d’en-tête |
| `RADIUS_CONTROL` | 6 | mesuré (bouton Exporter) | boutons, onglets, champs |
| `RADIUS_CLIP` | 4 | HYPOTHÈSE | clips de timeline et de partition |
| `STRIP_HEIGHT` | 32,0 | mesuré (règle 24 px, toolbar 32 px) | bande d’onglets, en-têtes, zone des contrôles de piste |
| `RULER_HEIGHT` | 24,0 | mesuré | règle temporelle |
| `TIMELINE_ROW_MAX_HEIGHT` | 84,0 | mesuré (rangée CapCut) | hauteur plafond des rangées de piste; les pistes compactes partagent l’espace visible |

Les jetons `PANEL_GAP`, `HEADER_HEIGHT`, `TOOLBAR_HEIGHT`, `CONTROL_SIZE` et `TOUCH_GAP` de la proposition initiale n’ont **pas** été retenus : aucun site du périmètre ne les consommait (les gouttières et hauteurs sont déjà imposées par la mise en page egui existante), et un jeton mort serait une fausse source de vérité. Les rayons sont typés `u8` car c’est la signature de `egui::CornerRadius`.

Les seuils de glissement et de rognage restent des comportements; la hauteur maximale des rangées, elle, est mesurée et déclarée explicitement.

## 6. Spécification d’implémentation

### Propriétaire unique

`native/track-content-desktop/src/app/editing_studio_theme.rs` devient le seul propriétaire :

```text
pub(super) const APP_BG / STRIP / PANEL / PANEL_RAISED / CANVAS / GUTTER /
ROW_SELECTED / SEPARATOR / HOVER / ACTIVE / INPUT_BG / ACCENT / ACCENT_HOVER /
TEXT / TEXT_MUTED / TEXT_DISABLED / TEXT_ICON / ON_ACCENT / ERROR / WARNING /
PLAYHEAD / PLAYHEAD_HANDLE / TEXTURE_TINT / GRID / BACKDROP / COMMENT_* / CLIP_* / PARTITION_* /
KEYFRAME_* : egui::Color32

pub(super) const RADIUS_PANEL / RADIUS_CONTROL / RADIUS_CLIP : u8
pub(super) const STRIP_HEIGHT / RULER_HEIGHT / TIMELINE_ROW_MAX_HEIGHT : f32
pub(super) const TEXT_TITLE / TEXT_PANEL_TITLE / TEXT_BODY / TEXT_SMALL / TEXT_MONO : f32

pub(super) fn ui_family() / bold_family() / mono_family() -> egui::FontFamily
pub(super) fn fonts_bound(ctx) -> bool
pub(super) fn ui_font(ctx, size) / bold_font(ctx, size) / mono_font(ctx, size) -> egui::FontId
pub(super) fn alpha(color, alpha: u8) -> egui::Color32
pub(super) fn color_from_rgb(rgb: [u8; 3]) -> egui::Color32
pub(super) fn install_fonts(ctx: &egui::Context)
pub(super) fn apply_visuals(style: &mut egui::Style, fonts_bound: bool)
```

`install_fonts` est appelé une seule fois par écran (`editing_studio_ui.rs`, à l’entrée) et vérifie une garde `ctx.data_mut` pour éviter les réenregistrements. `apply_visuals` remplace les surcharges locales de `editing_studio_editor_ui.rs` (`apply_studio_theme`) et fixe : sélection `alpha(ACCENT, 41)` + trait `ACCENT`, survol `HOVER`, actif `ACTIVE`, rayon `RADIUS_CONTROL`, `animation_time = 0.09`. Les anciens alias `STUDIO_CANVAS`/`STUDIO_BORDER`/`STUDIO_ACCENT` ne survivent que pour `editing_studio_rush_ui.rs` (hors périmètre), qui les consomme via `work_panel_ui.rs`.

Les bandes d’en-tête `STRIP` des panneaux ne réindentent aucun widget : le module réserve un emplacement `Shape::Noop` dans le peintre, puis y remplace une bande arrondie peinte derrière les contrôles déjà ajoutés (z-order egui). Les onglets `Médias` / `Séquences` / `Inspecteur` et les onglets de vue sont sans cadre (`Button::frame(false)`) avec soulignement `ACCENT` de 2 px sous l’onglet actif.

### Fichiers modifiés et rôle

| Fichier | Changement |
|---|---|
| `editing_studio_theme.rs` | tous les jetons, familles de police, helpers, visuels, test de contraste |
| `editing_studio_ui.rs` | `install_fonts` à l’entrée, fonds `APP_BG`, bouton primaire turquoise + encre `ON_ACCENT`, état vide neutre, libellé Studio `ACCENT` |
| `editing_studio_editor_ui.rs` | suppression des constantes locales dupliquées et des surcharges de style ; `apply_studio_theme` délègue à `apply_visuals` ; navigation en onglets `STRIP` + soulignement `ACCENT` |
| `editing_studio_composition_ui.rs` (+ `animation.rs`) | remplacement de toutes les couleurs uniques ; bande de composition `STRIP` ; panneaux `PANEL`/`SEPARATOR` ; aperçu ; inspecteur ; timeline `CANVAS`/`GUTTER`/`ROW_SELECTED` ; clips désaturés à bande de tête 3 px ; playhead `PLAYHEAD` ; `RULER_HEIGHT = 24` |
| `editing_studio_text_audio_ui.rs` | remplacement de tous les littéraux ; bandes `STRIP` ; partition alignée sur les jetons timeline ; playhead unifié |
| `editing_studio_design_ui.rs` | remplacement de tous les littéraux par les jetons (vue de conception du même écran) ; cartes de commentaire passées de surfaces claires à `PANEL_RAISED`/`PANEL` |

### Preuves attendues

1. `grep -n "Color32::"` sur les six fichiers de l’écran → **0 résultat** (construit par `alpha()`/`color_from_rgb()` dans le thème).
2. `STUDIO_CANVAS` / `STUDIO_BORDER` / `STUDIO_ACCENT` → uniquement déclarés dans `editing_studio_theme.rs` et consommés par `editing_studio_rush_ui.rs`, hors périmètre.
3. Aucun `PANEL_FILL`/`PANEL_STROKE`/`ACCENT` local hors thème.
4. Test unitaire de contraste dans le module de thème (nouveau, sans modifier les tests existants) : `TEXT`/`TEXT_MUTED`/`ACCENT`/`ON_ACCENT`/`ERROR`/`PLAYHEAD` ≥ 4,5:1 sur leurs fonds respectifs.
5. `cargo build` et `cargo test` verts, sans modification de tests existants.
6. Captures natives après build comparées aux captures de départ et aux maquettes.

### Mouvement

- Survol et pression : interpolation de 90 ms (valeur unique `style.animation_time = 0.09`), aucun déplacement d’élément.
- Changement de vue : état instantané, sans fondu ; le soulignement turquoise marque la sélection.
- Aucun mouvement décoratif ; pas de réduction de mouvement revendiquée (le produit n’expose pas ce réglage).

### État d’implémentation

| Étape | État |
|---|---|
| Jetons uniques et retrait des littéraux | terminé, `grep "Color32::"` = 0 sur les six fichiers |
| `cargo build` | vert (binaire standard et `--features gui-diagnostics`) |
| `cargo test` | vert, 542 réussis, 0 échec, 3 ignorés ; test de contraste compris |
| Captures après build | voir `after/` et la revue de fidélité dans [`INVENTORY.md`](INVENTORY.md#10-revue-de-fidélité-après-build) |
| Police Inter | **non commitée**, validation utilisateur requise avant tout ajout de fichier |

### Hors périmètre, écart assumé

- Barre d’outils de timeline : propriétaire `editing_studio_rush_ui.rs::toolbar`, hors fichiers autorisés ; conserve ses littéraux (turquoise `#00BECA` proche, séparateurs `#404040`, texte `#BEBEBE`). Voir [`INVENTORY.md`](INVENTORY.md#7-écart-de-périmètre-de-fichiers--à-trancher).
- Coquille applicative (onglets, menus, accent vert global) : `src/ui_theme.rs` reste interdit ; le Studio turquoise cohabite avec la coquille verte.
- Pixels WebView2 : non capturés.

## 7. Mise à jour après implémentation — 11 novembre 2026

Cette section remplace les limites et plafonds de largeur décrits dans §6 pour la parité Studio avec CapCut.

- La barre de timeline est maintenant comprise dans le périmètre : `editing_studio_rush_ui.rs::toolbar` conserve ses actions, utilise des cibles de 28 × 28 px et peint des icônes neutres `TEXT_ICON`/`TEXT`, désactivées `TEXT_DISABLED` et actives `ACCENT`. Les icônes visuelles restent autour de 16 px; cette valeur est relevée sur la capture, tandis que la hitbox n’est pas mesurable à l’image fixe.
- `panel_resize.rs` utilise des colonnes par défaut de 34 % Médias, 31 % Inspecteur et l’espace restant pour Aperçu. Les panneaux latéraux peuvent atteindre 720 px. Les captures du build `85339a61904a5dd331128e14427a9e6325f88c2a9d007c8ca19eef19e5236cd2` donnent environ 642 / 654 / 587 px à 1920 px de fenêtre.
- Le transport reprend le placement mesuré : timecode à gauche, Lecture centrée, curseur et plein écran à droite. Montage vidéo passe à un ratio de timeline large de 0,56 (plafond 540 px); la vue dédiée Timeline conserve son ratio de 0,52.
- Le dock Projets se replie à l’entrée dans le Studio à toutes les largeurs; le bouton global le rouvre. Si l’utilisateur l’a rouvert, les seuils responsive existants le replient sous 1180 px sans dock droit ou 1510 px avec dock droit.
- Les preuves et limites de la vague sont dans [`studio-capcut-parity-2026-11-11/README.md`](../studio-capcut-parity-2026-11-11/README.md). Les captures sont synthétiques; elles ne prouvent pas les clics, le rendu WebView2 ou l’état Release.
- Les commandes Delete left/right et Add marker sont présentes dans la barre du Studio. Les marqueurs sont persistés et dessinés sur la règle et les pistes; le clic droit permet de les ajouter ou les supprimer. Le raccord ripple de Delete left/right reste à comparer aux cas CapCut de clips liés, séquences et pistes verrouillées. Voir les limites actuelles dans le README de parité.
