# Spécification d'implémentation — Châssis unique de timeline (Option A)

**Statut :** Spécification validée avec maquettes pré-code (28 novembre 2026). **Non encore implémentée en Rust.**

---

## 1. Principe directeur : « Châssis unique + lentille métier »

Toutes les vues du Studio (`EditingStudioView::MontageVideo`, `ReferenceComparison`, `Timeline`, `TextAudioWorkshop`, `AudioWorkshop`, `ScriptVisuals`, `Rhythm`, `CodeArtefacts`, `FrameReview`) doivent rendre **une seule et même coque de timeline**, issue du socle [`editing_studio_composition_ui.rs`](../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs) (`draw_timeline_panel`).

Ce qui est **strictement invariant** sur les 9 vues :
1. **Barre d'onglets Chronologie** (`chronology_tabs::chronology_tabs_bar`, `28 px` ou `36 px` en débordement).
2. **Barre d'outils de timeline** (`32 px`) divisée en 3 zones fixes :
   - **Gauche fixe** : `[+]` | `[Sélection]` | `[↶]` `[↷]` `[✂ Couper]` `[⇤ Suppr. gauche]` `[⇥ Suppr. droite]` `[🗑 Suppr.]` `[🔖 Marqueur]` `[⇄ Raccorder]`.
   - **Îlot contextuel métier** (entre deux séparateurs verticaux, dédié uniquement aux actions propres à la vue active).
   - **Droite fixe** : `[🧲 Aimant]` `[🔗 Lier]` `[🎙 Micro]` | `[🔍−]` `[───●───]` `[🔍+]` `[⛶ Ajuster]`.
3. **Colonne d'en-têtes gauche unifiée** : largeur fixe **`UNIFIED_HEADER_WIDTH = 220.0` pt** en large (`>= 1180 pt`), **`172.0` pt** en compact (`< 1180 pt`).
4. **Règle temporelle unique** : hauteur `RULER_HEIGHT = 24.0` pt, graduations au format **`MM:SS.mmm`** (`00:00.000`), lignes de grille verticales `GRID()` continues sur toute la hauteur.
5. **Tête de lecture et géométrie de clips** : poignée `PLAYHEAD_HANDLE`, trait vertical unique aligné au pixel, clips rectangulaires `RADIUS_CLIP = 4` (plus de pilules sombres en vue `Texte`).

Ce qui varie **exclusivement par « lentille métier » (`TimelineLens`)** :
- Le filtre et le format d'en-tête des pistes affichées ;
- L'îlot contextuel au centre de la barre d'outils ;
- L'activation/désactivation (jamais la suppression ou le déplacement) des boutons de la barre commune qui ne s'appliquent pas à la lentille.

---

## 2. Jetons et constantes partagées (`editing_studio_theme.rs`)

Réutiliser les jetons existants de [`editing_studio_theme.rs`](../../../native/track-content-desktop/src/app/editing_studio_theme.rs) et y centraliser les mesures partagées :

| Constante | Valeur logique | Rôle |
| --- | --- | --- |
| `CHRONOLOGY_BAR_HEIGHT` | `28.0` (`36.0` si scroll) | Hauteur de la barre d'onglets `Chronologie` |
| `STRIP_HEIGHT` | `32.0` | Hauteur de la barre d'outils timeline |
| `RULER_HEIGHT` | `24.0` | Hauteur de la règle `MM:SS.mmm` |
| `UNIFIED_HEADER_WIDTH` | `220.0` (`172.0` si compact `< 1180 pt`) | Largeur unique de la colonne gauche sur les 9 vues |
| `RADIUS_CLIP` | `4` | Rayon unique des clips (vidéo, image, texte, audio, passage) |
| Surfaces & texte | `PANEL()`, `STRIP()`, `CANVAS()`, `GUTTER()`, `ROW_SELECTED()`, `SEPARATOR()`, `GRID()`, `ACCENT()`, `TEXT()`, `TEXT_MUTED()`, `TEXT_DISABLED()`, `TEXT_ICON()` | Thème clair/sombre unifié |

---

## 3. Contrat par vue / lentille (`TimelineLens`)

### A. `TimelineLens::Full` (`Montage vidéo`, `Timeline`, `Comparaison`, `Rythme`, `Code & Artefacts`, `Frame sélectionnée`)
- **Pistes affichées** : toutes les pistes de `Composition` (noms `Calque N` en mode étendu `Timeline`).
- **En-tête gauche (`220 px`)** : icônes `[🔒] [👁] [🔊] [⋮]` (`track_controls.rs`) + libellé complet de piste (gain de `+50 px` par rapport aux `148–170 px` actuels, évitant les troncatures `B-roll pa...`, `Titres &...`).
- **Îlot contextuel** : vide (sauf `Rythme` qui conserve `[A/B]` et `[Partager]` à droite comme aujourd'hui).

### B. `TimelineLens::TextWorkshop` (`Texte` — `EditingStudioView::TextAudioWorkshop`)
- **Suppression** : retrait du cadre arrondi spécifique (`corner_radius = 8`), du titre `TIMELINE`, du sélecteur déroulant `Chronologie 01 ▾`, de la règle `0s / 60s / 120s`, du bouton `Tout ajuster` et de l'en-tête `Pistes` sans icônes (`130 px`).
- **Onglets** : utilise `chronology_tabs_bar` (`Chronologie 01 / 02 / 03`).
- **Îlot contextuel** :
  - Bouton `[+ Passage]` (`add_passage_at_playhead`) ;
  - Si un passage ou clip est sélectionné : badge accentué `Passage · "..."` + `[✕]` + (si passage) `[✂ Scinder (S)]` + `[🗑 Supprimer]`.
- **Pistes filtrées** : pistes contenant un `AudioClip` de narration ou au moins un `TextClip` (même filtre métier que `text_audio_timeline_rows`), plus ligne `+ Nouvelle piste texte` au glisser d'un preset.
- **En-tête gauche (`220 px`)** : mêmes icônes `[🔒] [👁] [🔊] [⋮]` que le socle commun (masquer/verrouiller/couper directement depuis `Texte`).
- **Clips** : rectangles `RADIUS_CLIP = 4` avec liseré `CLIP_TEXT_HEAD` / `CLIP_AUDIO_HEAD`.

### C. `TimelineLens::AudioWorkshop` (`Audio` — `EditingStudioView::AudioWorkshop`)
- **Suppression** : retrait du sélecteur déroulant `Chronologie 01 ▾`, des boutons `Ajuster / 100% / Standard` redondants, de la règle `00:00 / 00:01` propre et de la barre d'outils isolée (`audio_ui/timeline_toolbar.rs`).
- **Onglets** : utilise `chronology_tabs_bar` (`Chronologie 01 / 02 / 03`).
- **Îlot contextuel** :
  - Timecode live `00:00.000 / 15:42.969` (`mono_font`) ;
  - Si piste Musique présente : capsule `[S'efface sous Voix]` (ou `[Ducking]` en étroit) ;
  - Capsule `[Mono]` + badge mesure `[● hors lecture]`.
- **Pistes filtrées (métier Audio conservé)** :
  - Bande de repère `V1 · Frames` (`26–28 px`) sous la règle ;
  - `Passages (repère)` ;
  - `Voix`, `Musique`, `Effets sonores` (avec barre sémantique `4 px`, `M`, `S`, `🔒`, `-120 dB`, `+ Voix`, `S'efface sous Voix`, vumètre, et clips waveform `AUDIO_CLIP_*`), le tout aligné sur **`UNIFIED_HEADER_WIDTH = 220 px`** et sur la règle `00:00.000` commune.
- **État vide sans composition** : conserve le rendu passif `paint_empty_timeline` aligné à `UNIFIED_HEADER_WIDTH = 220 px` et règle `00:00.000`.

### D. `TimelineLens::ScriptVisuals` (`Visuels` — `EditingStudioView::ScriptVisuals`)
- **Suppression** : retrait du timecode SMPTE `00:00:00:00`, du bouton `▶ Lire` dans la timeline, du bouton `⧉ Aperçu (PiP)` et du panneau `Aperçu Vidéo (PiP)` incrusté à droite (le lecteur principal `Chronologie 01` en haut à droite reste l'unique lecteur de la vue), ainsi que du titre `PISTES DE SYNCHRO`.
- **Onglets** : affiche `chronology_tabs_bar` (ou onglet de document synchro cohérent avec la barre supérieure).
- **Barre commune** : les actions non applicables aux placements (`Suppr. gauche`, `Suppr. droite`, `Raccorder`, `Lier`, `Micro`) restent présentes à leur position exacte en état désactivé (`enabled = false`). `Aimant` et `Scinder` agissent sur `ScriptVisualsUiState`.
- **Îlot contextuel** : compteur / action de transfert batch (`0 plan validé éligible` ou `Transférer N plans`) via `render_global_transfer_controls`.
- **Pistes filtrées (métier Visuels conservé)** : `Script / Passages`, `Voix · Waveform`, `Visuels (V1)` dans la même largeur **`UNIFIED_HEADER_WIDTH = 220 px`**, avec liseré d'accent `4 px` et sous-titre synthétique (`· N passages · Synchro mot`, `· A1 · Repère des silences`, `· N placés · M à illustrer`), règle `00:00.000`, grille `GRID()` et tête de lecture partagée.

---

## 4. Responsivité et largeur compacte (`< 1180 pt`)

1. **`UNIFIED_HEADER_WIDTH`** passe de `220.0 pt` à `172.0 pt` sous `1180.0 pt` (sur les 9 vues simultanément).
2. **Barre d'outils** : `horizontal_wrapped` / repli en deux lignes pour l'îlot contextuel en priorité avant de comprimer les icônes gauche/droite (jamais de superposition ni de masquage silencieux du zoom).
3. **Vues étroites Audio** : les libellés `S'efface sous Voix` deviennent `S'efface` sous `130 pt` utiles (déjà prévu dans `timeline_headers.rs`), et `Mono` passe avant le badge mesure si l'espace manque.

---

## 5. Architecture Rust cible (respect de `09-modularite.md`)

Ne pas grossir `editing_studio_composition_ui.rs` ni dupliquer des boucles de peinture :
1. **Extraire un module dédié** `native/track-content-desktop/src/app/editing_studio_timeline_chassis.rs` (ou sous-module `editing_studio_composition_ui/chassis.rs`) responsable de :
   - `TimelineLens` (`Full`, `TextWorkshop`, `AudioWorkshop`, `ScriptVisuals`) ;
   - `draw_chronology_header_and_toolbar(...)` (onglets + barre d'outils 3 zones avec slot `contextual_island: impl FnOnce(&mut egui::Ui)`) ;
   - `draw_unified_ruler(...)` (`00:00.000`, marqueurs, scrub tooltip, alignement playhead) ;
   - `unified_header_width(available_width: f32) -> f32`.
2. **Faire consommer ce châssis** par :
   - `editing_studio_composition_ui.rs` (`draw_timeline_panel`) ;
   - `editing_studio_text_audio_ui.rs` (remplace `timeline_panel` et `render_text_audio_timeline_zoom_controls` par `TimelineLens::TextWorkshop`) ;
   - `editing_studio_audio_ui/timeline.rs` (remplace `timeline_toolbar.rs` et `draw_ruler` par le châssis partagé, tout en conservant `timeline_headers.rs` et `timeline_clips.rs` pour le contenu Audio) ;
   - `editing_studio_script_visuals_ui/timeline.rs` (remplace `timeline_toolbar.rs`, supprime `timeline_pip.rs` de la zone timeline, garde `timeline_tracks.rs` dans le canevas du châssis).
3. **Tests et validations requis à l'implémentation** :
   - Tests headless vérifiant l'identité géométrique (`header_right`, `ruler_rect.top()`, `toolbar_rect.height()`, présence des onglets `Chronologie`) entre `Montage vidéo`, `Texte`, `Audio` et `Visuels` à `1920 × 1028` et `1280 × 820` ;
   - Captures diagnostiques `--features gui-diagnostics` post-build pour `Texte`, `Audio`, `Visuels` et `Montage vidéo` comparées aux maquettes de ce dossier.
