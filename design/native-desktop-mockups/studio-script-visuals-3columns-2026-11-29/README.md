# Visuels — 3 colonnes redimensionnables — 29 novembre 2026

Maquette de porte de conception pour la refonte de `EditingStudioView::ScriptVisuals`
(`native/track-content-desktop/src/app/editing_studio_script_visuals_ui.rs`).

## Écart constaté avant la refonte (code ↔ capture utilisateur)

- Colonne droite figée à `available_width.min(380.0)` (`editing_studio_script_visuals_ui.rs:707`).
- Lecteur plafonné par `script_visuals_preview_height` (maximum `260 px`) et empilé au-dessus de l'inspecteur, ce qui crée un verrou géométrique sur les écrans 16:9.
- Tuile d'import occupant la première cellule de la grille (`gallery.rs:690`), ne laissant qu'un visuel sur la première rangée en 2 colonnes.
- `Pourquoi ce visuel` et `Source` répétés entre `render_narrative_inspector` et `render_candidate_inspector`.

## Cible

| Zone | Rôle | Largeur |
|---|---|---|
| Colonne gauche | Galerie visuelle + bandeau compact d'import (glisser-déposer + URL) | ~36 % (2 colonnes dès `>= 474 px` utiles, 1 colonne en compact) |
| Splitter 1 | Poignée `Galerie ↔ Lecteur` (`panel_resize::vertical_panel_resize_handle`) | 4 pt + zone de préhension |
| Colonne centrale | Lecteur vidéo partagé `preview_panel`, pleine hauteur (`top_height`) | ~34 % |
| Splitter 2 | Poignée `Lecteur ↔ Inspecteur` (`panel_resize::vertical_panel_resize_handle`) | 4 pt + zone de préhension |
| Colonne droite | Inspecteur dédupliqué + Aperçu local au-dessus du pli + `Fiche détaillée & droits` repliable + transfert | ~30 % |
| Bas | Timeline unifiée (inchangée) | 100 % |

Repli : sous `available_width < 868 px` (minimum galerie 300 + lecteur 260 + inspecteur 300 + 2 splitters),
la vue bascule en sélecteur compact `Galerie | Lecteur | Inspecteur`.

## Images et revue avant code

- [`proposal-visuels-3columns-1920x1028.png`](proposal-visuels-3columns-1920x1028.png) — fenêtre large `1920 × 1028`, sidebar complète, galerie 2 colonnes avec bandeau d'import, lecteur centré pleine hauteur, inspecteur dédupliqué.
- [`proposal-visuels-3columns-1280x820.png`](proposal-visuels-3columns-1280x820.png) — fenêtre compacte `1280 × 820`, galerie 1 colonne avec bandeau d'import sur 2 rangées, 3 colonnes conservées.
- [`comparison-before-after-visuels.png`](comparison-before-after-visuels.png) — comparaison directe avec la capture utilisateur de référence.
- [`render-mockups.py`](render-mockups.py) — générateur déterministe Pillow aux jetons exacts de `editing_studio_theme.rs`.
- Explorations initiales conservées : `mockup-1920x1080.png`, `mockup-1280x820.png`, `mockup.html` (première passe Chrome headless comportant des écarts de sidebar et de boutons lecteur ; remplacées par `proposal-visuels-3columns-*.png` pour l'audit code ↔ maquette).

Revue `proposal-visuels-3columns-*.png` ↔ code et capture :
- Les 10 vues du Studio de la sidebar, le châssis timeline unifié, le header `Pilote Acte 1 — Chevaline` + `16:9`, et tous les libellés métier (`Visuels`, `Script & Passages`, `Skills`, `Galerie visuelle`, `Glisser un fichier`, `Ajouter la référence`, `Détails du visuel`, `Placer sur la timeline (Visuels · Recherche)`, `Passage lié`, `Créer un plan depuis ce passage`, `Pourquoi ce visuel`, `Aperçu vidéo local`, `Fiche détaillée & droits`) correspondent fidèlement aux propriétaires Rust.
- Aucune action ni aucun état existant n'est supprimé ou renommé.

## Limite

Les maquettes pré-code et les captures `gui-diagnostics` ci-dessous utilisent une fixture synthétique en profil temporaire isolé. L'application ouverte avant compilation conserve son binaire antérieur tant qu'elle n'est pas redémarrée ; les interactions souris/clavier continues (glisser des splitters, dépôt réel de fichier, édition de métadonnées) et le paquet Release restent hors validation live.

## Implémentation, vérifications et revue post-build (29 novembre 2026)

- **Propriétaires modifiés :**
  - `native/track-content-desktop/src/app/panel_resize.rs` (`resolve_script_visuals_widths`, constantes `SCRIPT_VISUALS_*` et 3 tests unitaires).
  - `native/track-content-desktop/src/app/app_state.rs` (`ScriptVisualsUiState::{gallery_width_override, inspector_width_override, inspector_metadata_expanded, inspector_rights_auto_expanded_candidate_id, compact_panel}`).
  - `native/track-content-desktop/src/app/editing_studio_script_visuals_ui.rs` (disposition 3 colonnes redimensionnables avec intersection `reader_rect`, repli compact `render_script_visuals_compact`, déduplication de `Pourquoi ce visuel` / `Source`, promotion d'aperçu local, `render_candidate_metadata` repliable avec auto-ouverture ponctuelle et badge `Droits à vérifier`).
  - `native/track-content-desktop/src/app/editing_studio_script_visuals_ui/gallery.rs` (`render_import_strip` compact au-dessus de la grille + passage de la grille `egui::Grid` à `(index + 1) % columns == 0`).
- **Tests et contrôles après le dernier edit :**
  - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --tests --jobs 2` : succès (0 erreur, 0 nouvel avertissement).
  - `cargo test ... panel_resize` : **8 passed; 0 failed**.
  - `cargo test ... script_visuals` : **103 passed; 0 failed** (`1597 filtered out`).
  - `git diff --check` sur les 4 fichiers Rust modifiés : succès.
- **Captures `gui-diagnostics` (bundle `507fd47f0e199f7756294e8450d06242d66c41fc1737594d6059fae3850133db`, exécutable SHA-256 `898beb68553904779a72796a173086ae837b8eec760cbb95ba0ebec7fa1d68a5`, `fixtureRevisionUnchanged: true`) :**
  - `1920 × 1028` : [`post-build/wide/editing-studio-script-visuals.png`](post-build/wide/editing-studio-script-visuals.png) (SHA-256 `a2071c433091685f4a26d2c43411502f63d0d2930be6045e480ad065f2443de1`).
  - `1280 × 820` : [`post-build/compact/editing-studio-script-visuals-compact.png`](post-build/compact/editing-studio-script-visuals-compact.png) (SHA-256 `6764f6378c0b214a514b5637bcbdb96aa7eeecc2e091ad30c1a924e79d71f799`).
- **Revue de fidélité visuelle :**
  - En `1920 × 1028`, les 3 colonnes s'affichent sans troncature ni chevauchement ; le bandeau d'import tient sur une seule ligne au-dessus de la grille 2 colonnes ; le lecteur 16:9 occupe toute la hauteur haute avec sa barre de transport complète ; l'inspecteur droit montre `Détails du visuel`, `Inspecteur narratif`, `Passage lié`, `Pourquoi ce visuel` (dédupliqué) et `Aperçu du média` au-dessus du pli.
  - En `1280 × 820`, la galerie passe proprement en 1 colonne avec le bandeau d'import sur 2 rangées (`Glisser un fichier` puis champ URL + `Ajouter la référence`), le lecteur passe en mode `Aperçu` compact, et les 3 colonnes restent lisibles au-dessus de la timeline unifiée.
