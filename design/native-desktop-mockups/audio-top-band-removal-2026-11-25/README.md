# Audio — suppression du bandeau supérieur et déplacement vers la timeline — 25 novembre 2026

## Demande utilisateur

Libérer l'espace occupé par le bandeau supérieur de la vue **Audio** (encadré en rouge dans la capture utilisateur) et déplacer les options qui y figuraient vers la zone **timeline**, comme sur les autres écrans du Studio (**Montage vidéo**, **Timeline**, **Texte**).

## Sources et comparaison code / capture

- **Capture de référence Audio (baseline)** : `media_1795583863465_2ba2f2a8.jpg` (1024 × 550 px uploadée, capture d'une fenêtre 1920 × 1031 px environ, vue **Audio**, projet *L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile*).
- **Capture de comparaison Montage vidéo** : `media_1795583918595_43b01c07.jpg`, où les trois panneaux supérieurs commencent immédiatement sous la barre de titre Windows (aucun bandeau intermédiaire).
- **Code propriétaire vérifié** :
  - `native/track-content-desktop/src/app/editing_studio_audio_ui.rs` (`audio_workbench_ui`, lignes 296–437) : contrairement à `editing_studio_composition_ui.rs` (`#[cfg(windows)] let band_has_content = false;`) et `editing_studio_text_audio_ui.rs` (`#[cfg(not(windows))]`), le bandeau `STRIP()` + `SEPARATOR()` restait rendu sous Windows uniquement pour porter :
    1. `[Chronologie 01 ▾]` (`editing_studio_composition_ui::composition_selector`, affiché quand `compositions.len() > 1`),
    2. `[Annuler]` (`workspace.composition.undo()`),
    3. `[Rétablir]` (`workspace.composition.redo()`).
  - `native/track-content-desktop/src/app/editing_studio_audio_ui/timeline_toolbar.rs` (`draw_timeline_toolbar`, lignes 24–247) :
    - `Annuler` (`TimelineIcon::Undo`, tooltip `"Annuler (Ctrl+Z)"`) et `Rétablir` (`TimelineIcon::Redo`, tooltip `"Rétablir (Ctrl+Y)"`) sont **déjà présents** dans la barre d'outils de la timeline Audio (visibles à droite du timecode dans la capture baseline).
    - `composition_selector` n'y était pas encore rendu (contrairement à `editing_studio_text_audio_ui.rs` ligne 3675 qui l'affiche sous `#[cfg(windows)]` quand `compositions.len() > 1`).
    - Observation complémentaire : dans `draw_timeline_toolbar`, le calcul `center_left = left_ui.cursor().max.x + ITEM_SPACING` / `center_right = right_ui.cursor().min.x - ITEM_SPACING` utilisait les bornes des `max_rect` (`0.55` et `0.45`) plutôt que les rectangles utilisés (`min_rect().right()` et `min_rect().left()`), donnant toujours `-12 px < 120 px` et masquant les commandes de zoom/densité (zone centrale vide visible dans la capture baseline).

## Maquettes déterministes

- `proposal-audio-top-band-removed-1920x1028.png` : proposition pleine fenêtre (1920 × 1028, jetons `editing_studio_theme.rs`) montrant l'absence de bandeau sous la barre de titre Windows et le sélecteur `Chronologie 01 ▾` placé dans la barre d'outils de la timeline Audio à droite de `Annuler` / `Rétablir`.
- `comparison-before-after-audio-toolbar.png` : comparaison directe avant / après entre les zones extraites de la capture utilisateur et la barre timeline proposée.

## Décision de design

1. **Suppression du bandeau supérieur sous Windows (`editing_studio_audio_ui.rs`)** : grouper le bandeau `band` (`titlebar_carries_header` / `STRIP()` / `SEPARATOR()`) sous `#[cfg(not(windows))]`, exactement comme dans `editing_studio_text_audio_ui.rs`. Les trois panneaux supérieurs (`Sources`, `Lecteur`, `Console & Mesures`) démarrent ainsi directement sous la barre de titre Windows (`0 px` perdus).
2. **Placement dans la barre timeline Audio (`timeline_toolbar.rs`)** :
   - Conserver `Annuler (Ctrl+Z)` et `Rétablir (Ctrl+Y)` déjà présents à côté du timecode dans `left_ui`.
   - Ajouter `composition_selector` sous `#[cfg(windows)]` lorsque `workspace.composition.compositions.len() > 1`, immédiatement après `Rétablir` + séparateur vertical, comme dans **Texte**. (Rendu unique par frame pour préserver l'unicité de l'ID `studio-composition-select`.)
   - Mesurer les zones réelles (`right_ui` posé en premier à droite, `left_ui` borné avant `right_ui`, puis `center_ui` entre `left_ui.min_rect().right()` et `right_ui.min_rect().left()`) afin que l'ajout de `Chronologie 01 ▾` n'entre jamais en collision avec `Mono` / mesure LUFS ni ne soit tronqué à `0.55 * width`, tout en rétablissant les contrôles de zoom/densité dans l'espace central libre.
3. **État vide sans composition** : quand `workspace.composition.active` est `None`, `audio_timeline_panel` conserve le rendu passif `paint_empty_timeline` sans toolbar (cohérent avec **Montage vidéo** et **Texte**).

## Contrôle des maquettes vs code et baseline

- Les libellés exacts conservés : `Chronologie 01` (via `composition_selector`), `Annuler (Ctrl+Z)`, `Rétablir (Ctrl+Y)`, `Couper`, `Aimantation`, `S'efface sous Voix` / `Ducking`, `Mono`, `hors lecture`, `Ajuster`, `Compact` / `Standard` / `Large`.
- Aucune action inventée ou retirée : l'annulation, le rétablissement, les raccourcis clavier (`Ctrl+Z`, `Ctrl+Y`, `Ctrl+Maj+Z`) et le changement de chronologie restent identiques.
