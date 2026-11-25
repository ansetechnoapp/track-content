# Spécification d'implémentation — contrôle de visibilité sur la ligne « VUES DU STUDIO »

## Périmètre

Ajouter, sur la ligne du titre **VUES DU STUDIO** de la sidebar Studio, le contrôle de visibilité
des vues déjà présent dans la barre de titre. Aucun changement de comportement : même icône,
même menu, mêmes règles d'activation, mêmes libellés. Le contrôle de la barre de titre est conservé.

## Contrats à préserver

| Élément | Contrat |
|---|---|
| Icône | `crate::shell_icons::Icon::StudioViews` |
| Nom accessible | **Afficher ou masquer les vues du Studio** |
| Activation | Désactivé quand `workspace.project_id` est vide |
| Menu | `Popup` de 328 px, en-tête **Vues du Studio** + compteur « N visibles », les dix vues de `STUDIO_VIEWS` avec case à cocher et ligne de statut, bouton **Rétablir les règles automatiques** |
| Écriture d'état | `editor_ui.set_studio_view_visibility_override` / `clear_studio_view_visibility_overrides`, portées projet |
| Barre de titre | Icône inchangée : 28 × 26, popup `BOTTOM_END` |

## Modifications

1. `src/app/studio_shell_theme.rs`
   - Constantes : `SECTION_LABEL_ROW_HEIGHT = 22.0` et `SIDEBAR_VIEWS_CONTROL_SIZE = vec2(24.0, 22.0)`.
   - `sidebar_section_label(ui, text, action_width, action)` : la ligne de titre alloue
     `disponible − action_width` × 22 px, peint le libellé en `LEFT_CENTER` (10 px, `TEXT_MUTED`),
     puis rend `action` dans le reste de la ligne. Le libellé reste peint, jamais widget.
     Appelant unique : `studio_views_sidebar_ui`.

2. `src/app/editing_studio_editor_ui.rs`
   - `studio_view_visibility_control` reçoit `size: egui::Vec2` et `popup_align: egui::RectAlign` ;
     le corps du menu est inchangé.
   - `studio_views_sidebar_ui(ui, ctx, workspace, editor_ui)` : `ctx` s'ajoute, `editor_ui` passe en
     `&mut`, et l'appel à `sidebar_section_label` encadre le contrôle en 24 × 22, popup `BOTTOM_START`.

3. `src/app/project_selector_ui.rs` — `active_project_sidebar` prend `editor_ui: &mut EditingStudioUiState`
   et transmet `ctx` à `studio_views_sidebar_ui`.

4. `src/app/shell_ui.rs` — passage de `&mut self.workspaces.editing_studio_ui` à
   `project_selector_ui::active_project_sidebar` ; le contrôle de la barre de titre est appelé avec
   `vec2(28.0, 26.0)` et `RectAlign::BOTTOM_END`.

5. `src/app/editing_studio_ui.rs` — `studio_action_bar` (surface non Windows / en-tête local) appelle
   le contrôle avec les mêmes arguments barre de titre.

## Points d'acceptation

- La ligne **VUES DU STUDIO** affiche le titre à gauche et l'icône à droite, sans chevaucher la
  capsule **Montage vidéo**.
- Le clic sur cette icône ouvre le menu des vues ; les cases à cocher modifient la liste des
  capsules de la sidebar, comme depuis la barre de titre.
- Sans projet actif, l'icône est désactivée dans les deux emplacements.
- Le menu ne dépasse pas le bord gauche de la fenêtre.

## Validation

- `cargo fmt -- --check` : aucun écart.
- `cargo check --message-format short` : terminé, sans avertissement (06:11, avant les éditions
  concurrentes décrites ci-dessous).
- `cargo test --bin track-content-desktop --jobs 2 editing_studio` : **844 réussis, 0 échec,
  1 ignoré** (06:20).
- `cargo build` : impossible dans cette session. Premier essai bloqué par
  `target/debug/track-content-desktop.exe` verrouillé par l'instance ouverte ; après arrêt de cette
  instance (autorisé par l'utilisateur le 25 novembre), la fermeture douce est restée bloquée dans
  la boucle `CancelClose` de `application_shutdown.rs` et le processus a dû être terminé de force.
  Le build a alors échoué de 19 erreurs `E0609` dans `editing_studio_text_audio_ui.rs`
  (`text_audio_captions_open`, `text_motion_skills_open`), fichier non touché par cette fiche : une
  autre session éditait le même arbre de travail (23 fichiers modifiés, `app_state.rs` écrit à 06:51).
- Capture post-build : produite hors arbre principal, dans un `git worktree` détaché à `6004aab6`
  contenant uniquement les cinq fichiers de cette fiche. Les quatre points annoncés comme restant à
  observer sont désormais vérifiés en natif (viewport 1920 × 1028, DPI 100 %) ; voir
  `README.md`, section « Preuve live », et les images horodatées `live-proof-2026-11-25/`.
- Audit du diff : geometry dupliquée corrigée (`SECTION_LABEL_ROW_HEIGHT` sert désormais de source
  unique aux 22 px), aucun identifiant de popup commun entre les deux instances (`Popup::default_response_id`
  dérive de `response.id`, donc du `Ui` appelant), libellé peint avant le bouton donc le hit-test
  reste la propriété du bouton, et un seul appelant de `sidebar_section_label` avec la nouvelle
  signature. Les instances barre de titre / barre d'actions sont inchangées : `git show HEAD` pose
  les mêmes 28 × 26 et `BOTTOM_END`, aujourd'hui passés en arguments.
- Accroc d'exécution à connaître : `rustfmt` lancé directement sur ces fichiers les reforme en
  entier, car les modules sous `#[cfg]` ne sont pas parcourus par `cargo fmt`. La validation de
  format reste `cargo fmt --check`.
