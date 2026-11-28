# Châssis unique de timeline — Option A (28 novembre 2026)

## Demande et décision utilisateur

L'utilisateur a relevé que les timelines variaient visuellement d'une vue du Studio à l'autre et a validé l'**Option A (« Châssis unique + lentille métier »)** avec les arbitrages suivants :
1. **Pistes** : châssis unique partout + pistes filtrées par métier dans **Texte**, **Audio** et **Visuels**.
2. **Barre d'outils** : barre commune fixe (onglets `Chronologie`, outils de base, aimant/lier/micro, zoom) + un **îlot contextuel métier** (`+ Passage` en Texte, timecode/`Mono`/mesure en Audio, transfert en Visuels), et retrait des contrôles redondants `▶ Lire` / `Aperçu (PiP)` de la timeline **Visuels**.
3. **Processus** : figer d'abord le contrat écrit et les maquettes pré-code avant toute modification Rust.

---

## Comparaison code ↔ captures de référence (9 vues utilisateur)

Captures fournies par l'utilisateur (`1024 × 576`, projet `00000016 · L'énigme de Chevaline`) confrontées au code courant :

| Vue (`EditingStudioView`) | Capture utilisateur | Implémentation actuelle vérifiée | État vis-à-vis du socle |
| --- | --- | --- | --- |
| `MontageVideo` | `media_1795844929312_114290ce.jpg` | `editing_studio_composition_ui::composition_editor_ui` (`expanded=false`) | **Socle unifié** |
| `ReferenceComparison` | `media_1795844912490_03faabfc.jpg` | `editing_studio_composition_ui::embedded_timeline_panel_ui` | **Socle unifié** |
| `Timeline` | `media_1795844895373_6b3e8294.jpg` | `editing_studio_composition_ui::composition_editor_ui` (`expanded=true`) | **Socle unifié** (mode `Calque N`) |
| `Rhythm` | `media_1795844825215_42705bf3.jpg` | `editing_studio_composition_ui::composition_editor_ui` (`expanded=false`) | **Socle unifié** (`+ A/B`, `Partager`) |
| `CodeArtefacts` | `media_1795844803511_0c61035a.jpg` | `editing_studio_composition_ui::embedded_timeline_panel_ui` | **Socle unifié** |
| `FrameReview` | `media_1795844765783_dac9227a.jpg` | `editing_studio_composition_ui::embedded_timeline_panel_ui` | **Socle unifié** |
| `TextAudioWorkshop` (**Texte**) | `media_1795844877906_8d462ef1.jpg` | `editing_studio_text_audio_ui.rs::timeline_panel` | **Divergente** (`TIMELINE`, menu déroulant, règle `0s/60s`, `130 px` sans icônes, clips pilules) |
| `AudioWorkshop` (**Audio**) | `media_1795844861543_1947d7b4.jpg` | `editing_studio_audio_ui/timeline.rs` | **Divergente** (barre propre, menu déroulant, règle `00:00`, `224 px` isolé) |
| `ScriptVisuals` (**Visuels**) | `media_1795844845400_ec9bc405.jpg` | `editing_studio_script_visuals_ui/timeline.rs` | **Divergente** (timecode SMPTE, `▶ Lire`, `Aperçu (PiP)` incrusté, `PISTES DE SYNCHRO`) |

---

## Maquettes déterministes et revue visuelle

Générées par [`render-mockups.py`](render-mockups.py) avec les jetons exacts de `editing_studio_theme.rs` :

- [`proposal-unified-timeline-chassis-anatomy.png`](proposal-unified-timeline-chassis-anatomy.png) — Anatomie comparée du châssis unique sur les 3 lentilles (`Texte`, `Audio`, `Visuels`).
- [`proposal-texte-unified-1920x1028.png`](proposal-texte-unified-1920x1028.png) — Vue **Texte** complète (`1920 × 1028`).
- [`proposal-audio-unified-1920x1028.png`](proposal-audio-unified-1920x1028.png) — Vue **Audio** complète (`1920 × 1028`).
- [`proposal-visuels-unified-1920x1028.png`](proposal-visuels-unified-1920x1028.png) — Vue **Visuels** complète (`1920 × 1028`).
- [`comparison-before-after-3-views.png`](comparison-before-after-3-views.png) — Comparaison directe Avant (captures utilisateur) vs Après (Option A).

### Contrôle maquettes ↔ code ↔ captures baseline
- **Passe 1 (corrigée)** : l'inspection visuelle initiale a relevé 4 défauts de maquette (chevauchement vertical entre bandes dans `anatomy.png`, glyphes emoji `□` non rendus par la police système dans PIL, troncature de `15:00.000` au bord droit, et débordement d'`Effets sonores` à `304 px`). Tous corrigés dans la version finale de `render-mockups.py` et revérifiés visuellement sur les 5 PNG.
- **Fidélité fonctionnelle** :
  - **Texte** conserve `+ Passage`, la sélection de passage (`Passage · "..."` + `×`), `Annuler`/`Rétablir`, `Chronologie 01/02/03`, les pistes narration + texte filtrées, et ajoute l'accès direct aux icônes de piste (`🔒 / 👁 / 🔊 / ⋮`).
  - **Audio** conserve `V1 · Frames`, `Passages (repère)`, `Voix / Musique / Effets sonores`, `M / S / 🔒`, `-120 dB`, `+ Voix`, `S'efface sous Voix`, vumètres, `Mono` et pastille de mesure live.
  - **Visuels** conserve `Script / Passages`, `Voix · Waveform`, `Visuels (V1)`, `Scinder`, `Aimant`, `Supprimer` et le statut de transfert batch ; supprime uniquement `▶ Lire` et `Aperçu (PiP)` devenus redondants avec le lecteur principal.
- **Critique design & état post-implémentation** :
  - *Hiérarchie & identité* : passer d'une vue à l'autre garde désormais le même axe vertical (`220 px`, compact `172 px` sous `1180 pt`) entre en-têtes et règle `00:00.000`, et libère `+50 px` de lisibilité sur les libellés de pistes du socle commun.
  - *Corrections issues de la revue visuelle post-build* :
    1. Repli compact (`980 × 680`) : remplacement de `ui.available_width()` (qui renvoyait la largeur de ligne entière dans `horizontal_wrapped()`) par `(ui.max_rect().right() - ui.cursor().left()).min(ui.available_width()) < 340.0` dans `editing_studio_timeline_chassis.rs` pour éviter tout chevauchement avec l'îlot contextuel en **Texte** et **Audio**.
    2. Bornage de `Visuels` : séparation stricte entre `headers_ui` et `canvas_ui` dans `editing_studio_script_visuals_ui/timeline.rs` et espacement adaptatif `effective_span` dans `paint_unified_ruler_ticks`.
    3. Barre `Chronologie` vide : masquage quand `compositions.len() < 2` pour supprimer la bande vide de `28 px` en **Texte** / **Audio**.

---

## Preuves post-implémentation et tests (28 novembre 2026)

- **Modules Rust implémentés** : `editing_studio_timeline_chassis.rs` (`draw_panel_shell`, `draw_unified_toolbar`, `draw_composition_toolbar`, `paint_unified_ruler_ticks`, `paint_unified_playhead`, tests unitaires), `editing_studio_theme.rs` (`CHRONOLOGY_BAR_HEIGHT`, `unified_header_width`), `editing_studio_rush_ui.rs`, `editing_studio_composition_ui.rs` (+ `chronology_tabs.rs`, `track_controls.rs`), `editing_studio_empty_timeline_ui.rs`, `editing_studio_text_audio_ui.rs`, `editing_studio_audio_ui/{timeline.rs,timeline_toolbar.rs}`, `editing_studio_script_visuals_ui.rs` (+ `timeline.rs`, `timeline_toolbar.rs`, `timeline_headers.rs`, `timeline_tracks.rs`) et `app_state.rs`.
- **Vérifications Rust après le dernier edit** :
  - `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` : succès.
  - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --tests --jobs 2` : succès.
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 editing_studio -- --test-threads=2` : **1038 passed; 0 failed; 1 ignored** (`synthetic_recording_stops_and_produces_a_finalized_wav`, `631 filtered out`).
  - `git diff --check` sur les fichiers modifiés : aucune erreur.
- **Captures `gui-diagnostics` (profil isolé, `TRACK_GUI_STUDIO_CHRONOLOGY_FIXTURE=1`, `RUSTFLAGS=-C link-arg=/STACK:8388608`)** :
  - [`post-build/montage-video-1920x1028.png`](post-build/montage-video-1920x1028.png) — SHA-256 `876C7E0041E2B5B66037AACAB03AB214DD2F28BD0AF5167E5D6402E3FE409F42`
  - [`post-build/texte-1920x1028.png`](post-build/texte-1920x1028.png) — SHA-256 `6F12946C76A27EC70605C32B2C1FB34050D27F32DF8C704177D267DDE78C2F0E`
  - [`post-build/audio-1920x1028.png`](post-build/audio-1920x1028.png) — SHA-256 `04B0488FE11E535C421CA14CFDE2FE30E9AD3D7D349D8C0A6D748CFB1085517D`
  - [`post-build/visuels-1920x1028.png`](post-build/visuels-1920x1028.png) — SHA-256 `E6DFCCD96545A3D45E8D7F201AF6C0049336FEA18325F2612166CEF630176759`
  - [`post-build/texte-compact-980x680.png`](post-build/texte-compact-980x680.png) — SHA-256 `5263681CF9C83A81E45042A52474CAD714E04069F903123DC6BA06C16707DC02`
  - [`post-build/audio-compact-980x680.png`](post-build/audio-compact-980x680.png) — SHA-256 `CA7E2734B1D5051BA3330E545D9E4BF08BCBD4707C3EE65512A39E281A72A2EB`
- **Limites explicites** : captures issues de fixtures diagnostiques isolées sans interaction souris/clavier continue en fenêtre Desktop live ; l'instance Desktop déjà ouverte avant compilation reste sur l'ancien binaire jusqu'au redémarrage, et la validation hors filtre `editing_studio` (`631` tests filtrés) n'a pas été exécutée dans ce lot.
