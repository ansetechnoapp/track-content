# LOT P3 — Rapport d’implémentation et de validation

- **Date :** 2026-12-11
- **Spécification :** [LOT-P3-SPEC.md](./LOT-P3-SPEC.md)
- **Résultat :** implémentation terminée; les portes obligatoires passent, dont la Porte Qualité **6/6 PASS (FAIL: 0, WARN: 0)**.

## Résumé

- `HostWakeup::request_repaint_after` réveille immédiatement pour les délais `<= 50 ms`; les délais longs restent couverts par la cadence adaptative, sans thread timer.
- `BridgeContext` porte le `HostWakeup`; `notify_host_wakeup` clone le handle et relâche le verrou avant d’émettre l’événement. Les commandes fenêtre, navigation, projet actif, navigateur, HyperFrames, audio natif et acquittements `agent.live.ack` réveillent l’hôte.
- `AgentLiveBridge::poll` ne construit son snapshot qu’au polling de l’acteur ou à l’exécution d’une requête; la publication du statut est dédupliquée après traitement des réponses. `needs_fast_tick()` signale les travaux en attente.
- La boucle `tao` réagit à `WindowEvent::Focused`; le slot CEF HyperFrames n’est créé que lorsqu’il est nécessaire. Le tick natif audio indique si une lecture est active.
- Cinq nouveaux tests couvrent les délais courts, les quatre cadences, les cinq commandes réveillantes et l’état de travail rapide AgentLive.

## Cadence et impact calculé

| État | Période | Cadence calculée | Réveils périodiques vs 12 ms avant P3 |
|---|---:|---:|---:|
| CEF visible ou lecture audio native | 16 ms | 62,5 Hz | 1,33× moins |
| Travail AgentLive en attente | 32 ms | 31,25 Hz | 2,67× moins |
| Inactif, fenêtre focalisée | 250 ms | 4 Hz | 20,83× moins |
| Inactif, fenêtre non focalisée / arrière-plan | 500 ms | 2 Hz | 41,67× moins |

Ces ratios sont calculés à partir des intervalles du code (`12 ms` auparavant, `16/32/250/500 ms` après); ils ne sont pas une mesure de CPU en fonctionnement. La baseline demandée a été capturée avec `appRunning: false`, donc aucun processus Desktop n’a fourni d’échantillons CPU ou mémoire.

## Tailles exactes et garde-fous

| Fichier / contrôle | Avant P3 | Après P3 | Seuil | Résultat |
|---|---:|---:|---:|---|
| `src/ui_v2/mod.rs` | 20 308 o | **24 407 o** | `< 25 600 o` | PASS, marge 1 193 o |
| `src/ui_v2/agent_live.rs` | 29 425 o | **30 587 o** | `< 35 840 o` | PASS, marge 5 253 o |
| `src/ui_bridge/mod.rs` | 45 154 o | **45 293 o** | `<= 46 500 o` | PASS, marge 1 207 o |
| Tous les `.rs` | — | **0 fichier > 204 800 o** | 0 | PASS |
| `resources/ui-v2/src/` | — | **0 fichier >= 46 080 o** | 0 | PASS |
| `#[allow(dead_code)]` ajouté par P3 | — | **0** | 0 | PASS |

Le worktree était déjà modifié avant P3, y compris dans `resources/ui-v2/`, `src/storage.rs`, `src/storage/maintenance.rs` et `build.rs`. Ces modifications préexistantes ont été préservées. L’ensemble des chemins sous `resources/ui-v2/` après la porte UI reste celui observé à l’état initial; le build frontend obligatoire n’a ajouté aucun nouveau chemin au statut Git initial. `Cargo.toml`, `Cargo.lock`, `build.rs`, `src/storage*` et `src/ui_v2/cef_compositor.rs` n’ont reçu aucun patch P3.

## Tests ajoutés

1. `host_wakeup_request_repaint_after_wakes_for_short_delays_only` — compteur incrémenté pour 0 et 16 ms, inchangé à 250 ms.
2. `host_repaint_interval_drops_to_idle_when_no_cef_or_audio_active` — 250 ms focalisé, 500 ms défocalisé, 32 ms avec travail AgentLive.
3. `host_repaint_interval_stays_60hz_when_cef_or_audio_active` — 16 ms pour viewport, HyperFrames ou lecture audio, même défocalisé.
4. `bridge_commands_trigger_host_wakeup_immediately` — les cinq commandes demandées portent le compteur à 5; `browser.state` et `hyperframes.state` le laissent à 5.
5. `agent_live_fast_tick_only_tracks_pending_work` — faux au repos, vrai avec une requête UI différée ou une completion en attente.

## Portes de validation — Section 6

Exécutées dans l’ordre requis. Les sorties complètes sont jointes dans la section « Transcriptions exactes » ci-dessous.

| Porte | Commande | Code | Résultat chiffré |
|---|---|---:|---|
| 1. Tailles / protections | Contrôle PowerShell des seuils, du diff protégé et des annotations | 0 | 24 407 / 30 587 / 45 293 o; 0 `.rs` trop grand; 0 source UI trop grande; 0 annotation |
| 2. Clippy strict | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | 0 | 0 warning; compilation réussie en 2 min 38 s |
| 3a. Tests `host_window` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop host_window --jobs 2 -- --test-threads=1` | 0 | 4 réussis, 0 échoué, 1 366 filtrés |
| 3b. Tests `ui_v2` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2 -- --test-threads=1` | 0 | 28 réussis, 0 échoué, 1 342 filtrés |
| 3c. Tests `ui_bridge` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge --jobs 2 -- --test-threads=1` | 0 | 96 réussis, 0 échoué, 1 274 filtrés |
| 3d. Suite complète | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- --test-threads=1` | 0 | Deux binaires : 1 367 réussis et 3 ignorés chacun; intégration : 7 réussis. Total : **2 741 réussis, 0 échoué, 6 ignorés**. |
| 4a. Porte qualité unifiée | `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2` | 0 | **6/6 PASS**, FAIL 0, WARN 0; durée 495,6 s |
| 4b. Baseline | `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2` | 0 | JSON synchronisé sur Drive; durée 6,53 s; 3 échantillons |

### Porte Qualité — résultats individuels

| Gate | Résultat | Durée | Détails |
|---|---|---:|---|
| 1. Workspace Hygiene | PASS | 4,3 s | Aucun artefact résiduel, aucune anomalie ASCII PowerShell |
| 2. Modularity Budget | PASS | 0,3 s | 0 Rust > 200 KB; 15 Rust entre 100 et 200 KB; 0 UI v2 source > 45 KB |
| 3. Cargo Check | PASS | 0,0 s | 0 erreur de compilation, prouvé par Clippy |
| 4. Cargo Clippy | PASS | 3,8 s | 0 warning / erreur |
| 5. Cargo Test | PASS | 390,2 s | 1 367 + 1 367 + 7 tests réussis; 6 ignorés; 0 échec |
| 6. UI v2 | PASS | 96,8 s | 0 erreur `svelte-check`; 79 assets; entrée et plus gros chunk 228,2 KB; dist 1 730,5 KB |

Le script a écrit `../maintenance-gate-report.md` et l’a synchronisé vers `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`.

## Baseline capturée

Fichier : `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json` (5 751 octets).

| Champ | Mesure |
|---|---:|
| `capturedAt` | `2026-12-11T09:51:51+01:00` |
| `durationSec` | 6,53 s |
| `sampleCount` / `intervalSeconds` | 3 / 2 s |
| Application Desktop active | non |
| Processeurs logiques | 8 |
| RAM visible / disponible | 32 486,91 / 16 782,63 MB |
| UI v2 entrée JS / dist total | 228,21 / 1 730,53 KB |
| Plus grand chunk / nombre d’assets | 228,21 KB / 79 |
| Exécutable debug / release | 64 365 / 43 838,5 KB |
| Base SQLite | 1 096 288 KB |
| Processus échantillonnés (`rustHost`, `webview2`, `cefBrowser`, `nodeScripts`, `other`, `total`) | 0 dans chaque catégorie; CPU et working set 0 |

La capture est valide comme mesure de l’état machine et des artefacts, mais **ne prouve pas une baisse mesurée de CPU ou de mémoire en veille**, car aucun processus de l’application n’était en cours. Les champs `qualityGate` et `cliInspect` du JSON sont nuls; la porte qualité a été exécutée séparément juste avant la capture.

## Écarts et limites consignés

- Une première compilation Clippy a révélé un délimiteur manquant autour de la boucle de réponses; la publication du statut a été déplacée après cette boucle. La compilation suivante a révélé que `workspace.cursor` est un `i64` (et non `u64` comme dans le type proposé); la clé de déduplication utilise le type réel. La commande Clippy finale et la Porte Qualité passent sans warning.
- L’essai additionnel `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` a signalé deux différences de formatage préexistantes dans `tests/no_unprotected_commands.rs` (lignes 189 et 290); ce fichier est hors du périmètre P3 et n’a pas été modifié. Ce n’est pas une porte de la Section 6.
- La baseline sans application ne permet pas de confirmer la charge réelle de l’hôte. Une capture avec Desktop actif sera nécessaire pour comparer working set et CPU sous les états au repos focalisé et arrière-plan.

## Transcriptions exactes

Les blocs ci-dessous reprennent les sorties stdout/stderr enregistrées par les commandes, avec le code de sortie indiqué dans le tableau des portes.


### 2. cargo clippy

```text
    Checking track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 38s
EXIT_CODE=0
```

### 3a. tests host_window

```text
   Compiling track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2m 34s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 4 tests
test host_window::tests::host_rect_intersect_partial_and_disjoint ... ok
test host_window::tests::host_rect_min_max_and_edges ... ok
test host_window::tests::host_wakeup_noop_is_safe ... ok
test host_window::tests::host_wakeup_request_repaint_after_wakes_for_short_delays_only ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1366 filtered out; finished in 0.02s
EXIT_CODE=0
```

### 3b. tests ui_v2

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.46s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 28 tests
test error_contract_tests::ui_v2_is_default_with_cli_and_bridge_preserved ... ok
test ui_bridge::parity_contract_tests::tests::modularized_ui_bridge_and_ui_v2_submodules_remain_present ... ok
test ui_bridge::parity_contract_tests::tests::ui_v2_screens_and_studio_views_exist_in_catalog ... ok
test ui_v2::agent_live::tests::agent_live_fast_tick_only_tracks_pending_work ... ok
test ui_v2::agent_live::tests::destination_and_studio_view_mapping_covers_all_canonical_aliases ... ok
test ui_v2::agent_live::tests::live_state_snapshot_satisfies_agent_control_contract ... ok
test ui_v2::agent_live::tests::navigate_and_message_commands_emit_push_events_and_complete ... ok
test ui_v2::agent_live::tests::shell_preferences_maps_to_settings_and_layout_rpcs ... ok
test ui_v2::agent_live_osr::tests::agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict ... ok
test ui_v2::agent_live_studio::tests::agent_live_ack_resolves_deferred_request ... ok
test ui_v2::agent_live_studio::tests::agent_live_browser_commands_use_exact_open_url_and_session_order ... ok
test ui_v2::agent_live_studio::tests::agent_live_shell_preferences_persists_compact_layout ... ok
test ui_v2::agent_live_studio::tests::agent_live_studio_render_and_silence_controls_enforce_revision_and_human_gates ... ok
test ui_v2::agent_live_studio::tests::agent_live_studio_skills_hard_delete_requires_confirm_true ... ok
test ui_v2::cef_compositor::tests::async_window_op_throttle_prevents_83hz_cross_process_flood ... ok
test ui_v2::cef_compositor::tests::clamp_cutout_clips_partial_overlap_and_rejects_empty ... ok
test ui_v2::cef_compositor::tests::foreign_zorder_is_always_async ... ok
test ui_v2::cef_compositor::tests::host_slot_target_hides_all_foreign_cef_siblings ... ok
test ui_v2::cef_compositor::tests::inactive_cef_sibling_above_webview_is_demoted_but_target_and_host_are_kept ... ok
test ui_v2::cef_compositor::tests::unauthorized_foreign_cef_siblings_are_hidden_strictly_by_surface_mode ... ok
test ui_v2::native_audio_host::tests::native_audio_host_updates_monitor_and_reports_honest_meter_when_idle ... ok
test ui_v2::tests::bridge_commands_trigger_host_wakeup_immediately ... ok
test ui_v2::tests::browser_viewport_mode_is_strictly_scoped_across_all_screens ... ok
test ui_v2::tests::host_repaint_interval_drops_to_idle_when_no_cef_or_audio_active ... ok
test ui_v2::tests::host_repaint_interval_stays_60hz_when_cef_or_audio_active ... ok
test ui_v2::window_drag::tests::compute_restored_drag_origin_keeps_cursor_proportional ... ok
test ui_v2::window_drag::tests::compute_titlebar_anchor_y_clamps_for_any_dpi ... ok
test ui_v2::window_drag::tests::pack_screen_lparam_preserves_negative_monitor_coordinates ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 1342 filtered out; finished in 1.96s
EXIT_CODE=0
```

### 3c. tests ui_bridge

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.16s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 96 tests
test ui_bridge::drive::tests::apply_config_updates_maps_all_fields_and_clamps_interval ... ok
test ui_bridge::drive::tests::parse_probe_identity_extracts_email ... ok
test ui_bridge::embedded_ui::tests::embedded_index_html_is_non_empty_and_all_referenced_assets_exist ... ok
test ui_bridge::embedded_ui::tests::embedded_ui_rejects_traversal_and_handles_leading_slash ... ok
test ui_bridge::handlers::projects_handlers::tests::update_info_md_archived_status_replaces_only_status_line ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_defaults_to_bottom_studio_with_badges ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_falls_back_to_first_visible_drawer_when_active_is_hidden ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_rejects_invalid_values_and_keeps_one_visible_drawer ... ok
test ui_bridge::inspect::tests::inspect_has_zero_side_effects_on_script_bridge_and_visuals ... ok
test ui_bridge::inspect::tests::inspect_rejects_invalid_depth_and_unknown_domain ... ok
test ui_bridge::inspect::tests::inspect_summary_and_full_validate_against_desktop_inspect_v1_schema ... ok
test ui_bridge::inspect::tests::render_controller_cached_status_and_subrender_are_non_blocking ... ok
test ui_bridge::inspect::tests::settings_show_returns_structured_preferences ... ok
test ui_bridge::inspect::tests::silence_manager_latest_summary_returns_idle_without_jobs ... ok
test ui_bridge::inspect::tests::ui_state_sync_feeds_desktop_inspect_and_live_snapshot ... ok
test ui_bridge::parity_contract_tests::tests::handlers_has_no_trivial_ok_true_stubs ... ok
test ui_bridge::parity_contract_tests::tests::modularized_ui_bridge_and_ui_v2_submodules_remain_present ... ok
test ui_bridge::parity_contract_tests::tests::ui_v2_screens_and_studio_views_exist_in_catalog ... ok
test ui_bridge::production::tests::compute_blockers_enforces_project_brief_and_required_inputs ... ok
test ui_bridge::production::tests::decide_review_rejects_empty_note_on_refusal ... ok
test ui_bridge::production::tests::loads_all_nine_recipes_with_labels ... ok
test ui_bridge::scripts::tests::collects_and_deduplicates_artifact_paths ... ok
test ui_bridge::scripts::tests::resolves_scope_project_id_correctly ... ok
test ui_bridge::studio_audio::tests::ducking_edits_target_music_and_list_voice_clips ... ok
test ui_bridge::studio_audio::tests::ducking_is_inactive_without_voice_clip ... ok
test ui_bridge::studio_audio::tests::kind_parser_accepts_ui_aliases ... ok
test ui_bridge::studio_comparison::tests::rejects_missing_montage_png ... ok
test ui_bridge::studio_comparison::tests::serializes_reference_candidate_origin ... ok
test ui_bridge::studio_comparison::tests::validates_example_slot_bounds ... ok
test ui_bridge::studio_data::tests::resolve_insert_track_id_creates_new_track_even_when_existing_is_free ... ok
test ui_bridge::studio_data::tests::resolve_insert_track_id_respects_max_composition_tracks ... ok
test ui_bridge::studio_motion_ops::tests::add_graphic_with_vector_rig_validates_and_persists ... ok
test ui_bridge::studio_motion_ops::tests::align_clips_centers_text_and_resets_video_position_keyframe ... ok
test ui_bridge::studio_motion_ops::tests::apply_camera_25d_generates_parallax_keyframes_proportional_to_depth ... ok
test ui_bridge::studio_motion_ops::tests::apply_motion_scene_json_rejects_invalid_schema_or_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::apply_motion_scene_json_updates_existing_graphic_in_snake_case_and_creates_without_clip_id ... ok
test ui_bridge::studio_motion_ops::tests::bake_audio_reactive_generates_smoothed_clamped_keyframes_from_peak_profile ... ok
test ui_bridge::studio_motion_ops::tests::bake_audio_reactive_supports_scale_xy_and_rejects_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_moves_and_eases_multiple_keys_atomically ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_rejects_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_supports_transform_group_target ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_merges_two_vector_layers_atomically ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_projects_lines_and_paths_preserving_relative_positions ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_subtract_builds_compound_evenodd_path ... ok
test ui_bridge::studio_motion_ops::tests::delete_transform_group_removes_group_and_its_keyframes ... ok
test ui_bridge::studio_motion_ops::tests::export_and_apply_motion_scene_json_roundtrips_vectors_masks_groups_and_keyframes ... ok
test ui_bridge::studio_motion_ops::tests::import_svg_graphic_parses_viewbox_paths_and_primitives ... ok
test ui_bridge::studio_motion_ops::tests::import_svg_graphic_rejects_empty_or_invalid_svg ... ok
test ui_bridge::studio_motion_ops::tests::set_clip_mask_adds_updates_and_removes_mask ... ok
test ui_bridge::studio_motion_ops::tests::toggle_template_collapse_flips_is_collapsed_flag ... ok
test ui_bridge::studio_motion_ops::tests::update_graphic_updates_style_and_vector_rig_respecting_lock ... ok
test ui_bridge::studio_motion_ops::tests::upsert_transform_group_creates_reassigns_and_prunes_empty_previous_group ... ok
test ui_bridge::studio_silence::tests::latest_summary_for_project_reads_ready_job_camel_case_fields ... ok
test ui_bridge::studio_silence::tests::reports_ripple_conflicts_from_locked_tracks_and_narrative_sequences ... ok
test ui_bridge::studio_silence::tests::validates_and_applies_multiple_remove_ranges_as_one_timeline_edit ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_commits_and_rolls_back_on_error ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_dry_run_leaves_comp_untouched ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_rejects_duplicate_ref_and_missing_kind ... ok
test ui_bridge::studio_stage_ops::tests::apply_stage_patch_rejects_wrong_schema_version ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_accepts_full_light_payload ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_roundtrip_keeps_world_and_deletes ... ok
test ui_bridge::studio_stage_ops::tests::locked_track_rejects_stage_mutations ... ok
test ui_bridge::studio_stage_ops::tests::set_clip_meta_and_upsert_action_validate ... ok
test ui_bridge::studio_stage_ops::tests::world_apply_same_world_preserves_previous_overrides ... ok
test ui_bridge::studio_text_audio::tests::empty_operation_batch_is_rejected_before_touching_the_store ... ok
test ui_bridge::studio_text_audio::tests::invalid_operation_payload_names_the_rejected_field ... ok
test ui_bridge::studio_text_audio::tests::projection_serializes_segment_kinds ... ok
test ui_bridge::studio_text_audio::tests::render_engine_parser_accepts_known_ids_only ... ok
test ui_bridge::studio_text_audio::tests::state_exposes_catalog_engines_and_cost_profiles ... ok
test ui_bridge::studio_text_audio::tests::timeline_rows_only_keep_tracks_with_text_or_audio ... ok
test ui_bridge::studio_timeline_ops::tests::delete_left_side_splits_and_ripples_main_track ... ok
test ui_bridge::studio_timeline_ops::tests::delete_right_side_keeps_prefix ... ok
test ui_bridge::studio_timeline_ops::tests::duplicate_single_clip_appends_contiguous_copy ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_auto_stacks_when_target_track_overlaps ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_compacts_main_track_when_magnet_enabled ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_insert_track_at_index_zero_creates_top_track ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_moves_linked_group_atomically ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_overlapping_visual_track_stacks_above_instead_of_origin ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_text_dropped_on_audio_track_zero_auto_stacks_above_never_bounces_back ... ok
test ui_bridge::studio_timeline_ops::tests::parse_share_targets_parses_ranges_and_clips ... ok
test ui_bridge::studio_timeline_ops::tests::paste_track_duplicates_at_playhead_and_merges ... ok
test ui_bridge::studio_timeline_ops::tests::reset_transformations_succeeds_on_image_clip_and_clears_all_keyframes ... ok
test ui_bridge::studio_timeline_ops::tests::set_keyframes_batch_accepts_snake_case_and_replaces_existing_frame ... ok
test ui_bridge::studio_timeline_ops::tests::set_keyframes_batch_updates_multiple_properties_atomically ... ok
test ui_bridge::studio_video_review::tests::export_file_names_strip_reserved_characters ... ok
test ui_bridge::tests::desktop_inspect_rpc_returns_structured_host_state ... ok
test ui_bridge::tests::embedded_bridge_server_serves_health_and_rejects_unauthenticated_media ... ok
test ui_bridge::tests::embedded_ui_http_serves_index_and_referenced_javascript_with_cache_headers ... ok
test ui_bridge::tests::internal_notify_rejects_missing_token_and_broadcasts_valid_event ... ok
test ui_bridge::tests::media_range_parser_and_percent_decoder_handle_edge_cases ... ok
test ui_bridge::tests::open_media_file_rejects_paths_outside_allowed_roots ... ok
test ui_bridge::tests::rpc_dispatcher_handles_navigation_window_and_diagnostics ... ok
test ui_bridge::tests::sanitize_drop_filename_strips_traversal_and_unsafe_chars ... ok
test ui_bridge::tests::studio_assets_catalogs_and_presets_are_exposed_cleanly ... ok
test ui_bridge::tests::window_command_parses_known_actions_and_rejects_unknown ... ok

test result: ok. 96 passed; 0 failed; 0 ignored; 0 measured; 1274 filtered out; finished in 34.72s
EXIT_CODE=0
```

### 3d. suite cargo test complète

```text
   Compiling track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 16m 09s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 1370 tests
test agent_cli::agent_runs::agent_contract_tests::agent_task_submission_requires_the_exact_project_id_of_its_plan ... ok
test agent_cli::agent_runs::agent_contract_tests::plan_request_keeps_legacy_v1_readable_but_actions_require_exact_project_id ... ok
test agent_cli::capcut::tests::caption_conversion_requires_exact_titles_and_exact_draft_id ... ok
test agent_cli::capcut::tests::capture_preflight_request_is_versioned_and_rejects_file_paths_and_confirmation_fields ... ok
test agent_cli::capcut::tests::cut_preview_request_is_versioned_closed_and_typed ... ok
test agent_cli::capcut::tests::transition_plan_request_is_versioned_closed_and_bounded ... ok
test agent_cli::dossiers::contract_tests::dossier_list_response_preserves_the_v1_project_fields ... ok
test agent_cli::dossiers::contract_tests::dossier_show_response_preserves_documents_prompts_and_revisions ... ok
test agent_cli::dynamic_text::tests::requests_have_a_closed_versioned_schema ... ok
test agent_cli::editing_studio::code_artefacts::tests::classify_records_and_reloads_the_creative_role ... ok
test agent_cli::editing_studio::code_artefacts::tests::purge_deletes_only_the_confirmed_fingerprint_and_journals_its_role ... ok
test agent_cli::editing_studio::code_artefacts::tests::purge_rechecks_the_expected_fingerprint_before_deleting ... ok
test agent_cli::editing_studio::code_artefacts::tests::purge_requires_confirmation_and_fails_closed_on_unverified_state ... ok
test agent_cli::editing_studio::code_artefacts::tests::requests_are_strict_and_paths_are_project_relative ... ok
test agent_cli::editing_studio::code_artefacts::tests::scan_exposes_artifacts_without_mutating_the_project ... ok
test agent_cli::editing_studio::creative_proposals::tests::preview_report_must_match_the_requested_run_identity ... ok
test agent_cli::editing_studio::creative_proposals::tests::running_preview_receipt_is_not_fabricated_as_failed_at_soft_timeout ... ok
test agent_cli::editing_studio::creative_proposals::tests::terminal_receipts_are_distinguished_from_indeterminate_effects ... ok
test agent_cli::editing_studio::motion_studio::c3_tests::cli_motion_scene_export_and_apply_roundtrip ... ok
test agent_cli::editing_studio::motion_studio::c3_tests::parse_track_depths_handles_snake_camel_non_finite_and_absent ... ok
test agent_cli::editing_studio::motion_studio::tests::preview_composition_auto_resolves_gsap_runtime_and_default_frames ... ok
test agent_cli::editing_studio::quiz::tests::add_quiz_clamps_duration_and_creates_dedicated_track ... ok
test agent_cli::editing_studio::quiz::tests::add_quiz_supports_landscape_and_rejects_unsupported_ratios_and_templates ... ok
test agent_cli::editing_studio::quiz::tests::quiz_update_and_unpack_work_without_a_window ... ok
test agent_cli::editing_studio::recap::tests::plan_reports_sources_shots_and_derived_composition_without_mutating_source ... ok
test agent_cli::editing_studio::recap::tests::selected_clip_ids_must_be_unique_existing_visible_image_or_video_clips ... ok
test agent_cli::editing_studio::script_visual_bounded_json_tests::bounded_reader_accepts_exact_limit ... ok
test agent_cli::editing_studio::script_visual_bounded_json_tests::bounded_reader_rejects_growth_past_configured_limit ... ok
test agent_cli::editing_studio::script_visuals::tests::agent_import_forces_provenance_and_unverified_rights ... ok
test agent_cli::editing_studio::script_visuals::tests::agent_import_rejects_idea_and_empty_reference_candidates ... ok
test agent_cli::editing_studio::script_visuals::tests::agent_video_metadata_is_replaced_with_inspected_source_metadata ... ok
test agent_cli::editing_studio::script_visuals::tests::auto_approval_rejects_noncontiguous_passage_coverage ... ok
test agent_cli::editing_studio::script_visuals::tests::bounded_media_hash_rejects_a_file_over_the_limit ... ok
test agent_cli::editing_studio::script_visuals::tests::exact_timed_passage_bounds_clear_timing_review_independently_of_approval ... ok
test agent_cli::editing_studio::script_visuals::tests::import_request_supports_composition_id_and_new_chronology ... ok
test agent_cli::editing_studio::script_visuals::tests::imported_agent_placements_are_proposed_and_timing_needs_review ... ok
test agent_cli::editing_studio::script_visuals::tests::local_media_must_remain_inside_the_media_hub_and_match_its_hash ... ok
test agent_cli::editing_studio::script_visuals::tests::passages_must_match_canonical_script_character_offsets ... ok
test agent_cli::editing_studio::script_visuals::tests::provenance_fields_alone_do_not_declare_transfer_rights ... ok
test agent_cli::editing_studio::script_visuals::tests::request_rejects_agent_supplied_provenance ... ok
test agent_cli::editing_studio::script_visuals::tests::request_uuid_is_canonicalized_before_idempotency_lookup ... ok
test agent_cli::editing_studio::script_visuals::tests::script_visuals_show_exposes_passages_candidates_placements_and_transfer_state ... ok
test agent_cli::editing_studio::script_visuals::tests::transfer_all_dry_run_then_confirm_inserts_three_verified_images_at_requested_times ... ok
test agent_cli::editing_studio::script_visuals::tests::transfer_all_options_require_track_and_default_to_dry_run ... ok
test agent_cli::editing_studio::script_visuals::tests::word_timing_is_preserved_and_kept_under_review ... ok
test agent_cli::editing_studio::skills::tests::section_keys_round_trip_through_the_shared_parser ... ok
test agent_cli::editing_studio::skills::tests::skill_edit_actions_reject_unknown_values ... ok
test agent_cli::editing_studio::stage_director::tests::stage_cli_roundtrip_and_stale_revision_check ... ok
test agent_cli::editing_studio::template::save_custom_tests::save_custom_enforces_revision_guards_collisions_and_builds_manifest ... ok
test agent_cli::editing_studio::template::save_custom_tests::the_request_is_strict_about_unknown_fields_and_required_bounds ... ok
test agent_cli::editing_studio::template::save_custom_tests::the_request_rejects_empty_duplicate_and_invalid_selections ... ok
test agent_cli::editing_studio::template::show_tests::apply_rejects_mismatched_expected_skill_sha256_and_passes_when_exact ... ok
test agent_cli::editing_studio::template::show_tests::hide_backdrop_track_supports_playbook_t_fond ... ok
test agent_cli::editing_studio::template::show_tests::show_payload_exposes_parameters_components_bounds_and_preview_recipe ... ok
test agent_cli::editing_studio::template::show_tests::show_rejects_unknown_template_ids ... ok
test agent_cli::editing_studio::template::show_tests::show_skill_verification_reports_mismatch_and_keeps_actual_digest ... ok
test agent_cli::editing_studio::text_audio::tests::check_estimates_text_overflow_and_simultaneous_visual_overlap ... ok
test agent_cli::editing_studio::text_audio::tests::script_pages_use_unicode_scalar_offsets_without_splitting_utf8 ... ok
test agent_cli::editing_studio::text_audio::tests::the_catalogue_documents_every_text_audio_action ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_delete_refuses_the_last_composition ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_duplicate_forks_identity_and_detaches_design_frames ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_rename_trims_and_bounds_the_name ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_reorder_requires_an_exact_permutation ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_requests_reject_unknown_fields ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::edit_request_accepts_both_operation_lists_in_order_and_rejects_unknown_fields ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::sequence_request_decodes_operations_and_rejects_unknown_fields ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::timeline_preview_request_contract_validates_tiers_and_bounds ... ok
test agent_cli::editing_studio::timeline_assets::tests::asset_and_transfer_requests_decode_strictly ... ok
test agent_cli::editing_studio::timeline_assets::tests::asset_path_components_reject_traversal_and_invalid_ids ... ok
test agent_cli::editing_studio::timeline_assets::tests::expected_sha256_is_format_checked_and_compared_case_insensitively ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_lock_is_exclusive_and_persists_after_drop ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_rollback_preserves_media_overwritten_with_another_hash ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_rollback_preserves_preexisting_media_and_waveform ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_rollback_removes_only_files_created_by_the_import ... ok
test agent_cli::editing_studio::timeline_assets::tests::move_preparation_detaches_templates_before_removing_their_clips ... ok
test agent_cli::editing_studio::timeline_assets::tests::move_preparation_prunes_cross_track_linked_groups ... ok
test agent_cli::editing_studio::timeline_assets::tests::move_preparation_removes_clips_and_preserves_the_original ... ok
test agent_cli::editing_studio::timeline_assets::tests::replacement_requires_both_referenced_and_destination_media_to_be_missing ... ok
test agent_cli::editing_studio::timeline_assets::tests::revision_guard_rejects_stale_compositions ... ok
test agent_cli::editing_studio::timeline_assets::tests::track_payload_copies_assets_and_clips_into_a_new_track ... ok
test agent_cli::editing_studio::timeline_assets::tests::track_payload_rejects_same_asset_id_with_different_content ... ok
test agent_cli::editing_studio::timeline_assets::tests::transfer_destination_requires_an_explicit_exclusive_target ... ok
test agent_cli::editing_studio::timeline_catalog_tests::catalog_lists_every_timeline_and_sequence_action ... ok
test agent_cli::media_catalog::tests::request_is_versioned_and_rejects_unknown_top_level_fields ... ok
test agent_cli::projects::c3_tests::cli_projects_archive_and_settings_update_persist_cleanly ... ok
test agent_cli::projects::contract_tests::agent_context_lists_at_most_25_projects_and_reports_total_counts ... ok
test agent_cli::projects::contract_tests::project_discovery_matches_the_agent_context_schema ... ok
test agent_cli::projects::contract_tests::project_list_page_rejects_non_numeric_arguments ... ok
test agent_cli::projects::contract_tests::selected_context_marks_cached_identity_unverified_without_claiming_sync ... ok
test agent_cli::results::contract_tests::artifact_page_response_uses_null_offset_for_the_last_page ... ok
test agent_cli::results::contract_tests::artifact_text_pages_validate_offsets_and_bound_limits ... ok
test agent_cli::results::contract_tests::history_page_limits_are_bounded ... ok
test agent_cli::results::contract_tests::operation_page_response_keeps_the_v1_shape_and_project_scope ... ok
test agent_cli::results::contract_tests::paged_result_commands_reject_empty_project_ids ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_1_chronology_and_transport_contracts ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_2_studio_controls ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_3_studio_controls ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_5_shell_panel_and_dossier_contracts ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_specialized_studio_contracts ... ok
test agent_cli::schemas::tests::every_schema_file_on_disk_is_indexed ... ok
test agent_cli::schemas::tests::lot_3_cli_schemas_validate_edit_transfer_and_captures_requests ... ok
test agent_cli::schemas::tests::lot_4_schemas_cover_skills_capcut_browser_and_gemini ... ok
test agent_cli::schemas::tests::schema_ids_and_files_resolve ... ok
test agent_cli::shortcuts::c3_tests::no_egui_wording_in_shortcuts_or_tool_catalog ... ok
test agent_cli::shortcuts::tests::every_shortcut_declares_either_a_command_or_an_explicit_exclusion ... ok
test agent_cli::shortcuts::tests::shortcuts_catalog_entries_are_well_formed_and_unique_per_context ... ok
test agent_cli::speech_review::tests::requests_are_versioned_and_reject_unknown_fields ... ok
test agent_registry::tests::action_history_persists_and_prunes_cleanly ... ok
test agent_registry::tests::agent_full_coverage_contract ... ok
test agent_registry::tests::agent_registry_integrity_and_zero_egui_leak ... ok
test agent_registry::tests::cli_catalog_has_no_invented_roots_and_covers_core_families ... ok
test agent_registry::tests::generated_outputs_validate_against_new_v1_schemas ... ok
test agent_registry::tests::headless_context_reads_running_flag_and_session_state ... ok
test agent_registry::tests::registry_aggregates_real_studio_skills_across_four_sections ... ok
test agent_registry::tests::registry_covers_all_tool_catalog_scripts ... ok
test agent_registry::tests::registry_cross_references_resolve ... ok
test agent_registry::tests::registry_evaluates_all_nine_preconditions_truthfully ... ok
test agent_registry::tests::registry_ids_are_unique_and_non_empty ... ok
test agent_registry::tests::registry_live_actions_match_contract_capabilities ... ok
test agent_registry::tests::registry_schema_refs_exist_in_embedded_schemas ... ok
test agent_registry::tests::rpc_search_and_suggest_populate_bridge_runtime_context ... ok
test agent_registry::tests::search_filters_by_domain_category_surface_risk_and_executable_now ... ok
test agent_registry::tests::search_handles_french_accents_aliases_and_ranking ... ok
test agent_registry::tests::suggest_never_returns_empty_on_active_project_with_composition_and_no_history ... ok
test agent_registry::tests::suggest_triggers_anti_loop_guard_after_two_consecutive_failures ... ok
test agent_registry::tests::suggest_uses_runtime_context_and_workflow_transitions ... ok
test agent_runtime::actor::tests::a_full_command_channel_refuses_without_blocking_the_caller ... ok
test agent_runtime::actor::tests::a_full_command_queue_retries_shutdown_without_blocking_the_caller ... ok
test agent_runtime::actor::tests::deferred_blocking_request_does_not_unblock_for_an_earlier_completion ... ok
test agent_runtime::actor::tests::deferred_blocking_request_resumes_only_after_its_completion ... ok
test agent_runtime::actor::tests::each_poll_handles_at_most_eight_requests_in_fifo_order ... ok
test agent_runtime::actor::tests::event_pages_advance_monotonically_and_continue_on_the_next_poll ... ok
test agent_runtime::actor::tests::failed_completion_retries_without_recording_the_message_event_twice ... ok
test agent_runtime::actor::tests::heartbeat_continues_without_another_poll ... ok
test agent_runtime::actor::tests::opening_the_session_does_not_block_the_caller ... ok
test agent_runtime::actor::tests::refused_session_open_is_reported_from_the_worker ... ok
test agent_runtime::actor::tests::shutdown_reports_a_successful_session_close_after_persisting_it ... ok
test agent_runtime::actor::tests::shutdown_reports_sqlite_failure_and_rolls_back_the_partial_close ... ok
test agent_runtime::contract::tests::lot4_gemini_requires_explicit_authorization_and_bounded_text ... ok
test agent_runtime::contract::tests::lot4_regenerate_candidate_and_project_review_are_strict ... ok
test agent_runtime::contract::tests::lot4_skills_capcut_and_browser_operations_are_strict ... ok
test agent_runtime::contract::tests::panel_navigation_accepts_dossier_and_rejects_removed_or_unknown_views ... ok
test agent_runtime::contract::tests::shell_preferences_accept_one_bounded_setting_at_a_time ... ok
test agent_runtime::contract::tests::studio_audio_tts_enforces_purpose_text_limits_and_enum_values ... ok
test agent_runtime::contract::tests::studio_audio_tts_requires_explicit_fields_and_rejects_forbidden_voices ... ok
test agent_runtime::contract::tests::studio_broll_agent_command_rejects_invalid_source_and_range ... ok
test agent_runtime::contract::tests::studio_broll_agent_command_roundtrips_and_accepts_long_timeout ... ok
test agent_runtime::contract::tests::studio_review_control_is_strict_and_bounded ... ok
test agent_runtime::contract::tests::work_panel_control_is_strict_and_bounded ... ok
test agent_runtime::tests::application_close_waits_for_the_actor_and_requires_a_choice_after_failure ... ok
test agent_runtime::tests::cancellation_is_atomic_and_completion_retries_do_not_duplicate_events ... ok
test agent_runtime::tests::command_idempotency_reservation_and_completion_do_not_replay_actions ... ok
test agent_runtime::tests::commands_for_a_previous_window_never_move_to_its_replacement ... ok
test agent_runtime::tests::deferred_studio_preview_allows_cold_start_deadline_only_for_preview_commands ... ok
test agent_runtime::tests::desktop_live_capabilities_advertise_the_lot2_studio_controls ... ok
test agent_runtime::tests::desktop_live_capabilities_advertise_the_lot3_studio_controls ... ok
test agent_runtime::tests::desktop_live_capabilities_schema_lists_studio_panels_and_lot_5_controls ... ok
test agent_runtime::tests::dialogue_survives_session_close_with_original_author_and_project ... ok
test agent_runtime::tests::event_cursor_is_lossless_across_pages_and_other_window_events ... ok
test agent_runtime::tests::invalid_requests_and_unknown_fields_are_refused_before_enqueue ... ok
test agent_runtime::tests::lot1_chronology_and_transport_validation_rejects_unsafe_values ... ok
test agent_runtime::tests::lot2_audio_analysis_commands_reject_out_of_range_values_and_unknown_fields ... ok
test agent_runtime::tests::lot2_render_silence_and_speech_commands_round_trip_and_validate ... ok
test agent_runtime::tests::lot4_capabilities_advertise_skills_capcut_and_browser_and_match_the_schema_enum ... ok
test agent_runtime::tests::lot4_gemini_regeneration_and_browser_values_are_rejected ... ok
test agent_runtime::tests::lot4_gemini_skills_capcut_and_browser_commands_round_trip_and_validate ... ok
test agent_runtime::tests::mailbox_rejects_absent_closed_and_expired_windows ... ok
test agent_runtime::tests::request_schema_and_serde_agree_on_all_command_variants ... ok
test agent_runtime::tests::studio_panels_rejects_design_and_frame_duplicate_visibility_override ... ok
test agent_runtime::tests::studio_preview_command_allows_an_omitted_range_for_native_auto_selection ... ok
test agent_runtime::tests::studio_preview_command_validates_range_and_target_frames ... ok
test agent_runtime::tests::studio_reveal_accepts_montage_video_view ... ok
test agent_runtime::tests::studio_reveal_accepts_text_audio_workbench_view ... ok
test agent_runtime::tests::studio_reveal_and_panel_commands_cover_every_real_view ... ok
test agent_runtime::tests::timeline_view_command_rejects_invalid_numeric_ranges ... ok
test agent_runtime::tests::unconfirmed_sessions_mark_pending_effects_without_changing_receipt_status ... ok
test artifact_access::tests::cancellation_removes_partial_export_and_preserves_existing_files ... ok
test artifact_access::tests::export_preserves_collisions_and_removes_only_its_own_invalid_copy ... ok
test dossiers::tests::concurrent_artifact_destination_hash_error_keeps_rename_and_hash_context ... ok
test dossiers::tests::concurrent_artifact_destination_with_different_hash_keeps_rename_error ... ok
test dossiers::tests::concurrent_artifact_destination_with_expected_hash_is_idempotent ... ok
test dossiers::tests::dossier_import_cancellation_cleans_pending_copy_and_can_resume_idempotently ... ok
test dossiers::tests::dossier_write_lock_serializes_mutations_and_releases_on_error ... ok
test dossiers::tests::export_copy_inside_project_root_uses_the_shared_write_lock ... ok
test dossiers::tests::export_never_overwrites_a_file ... ok
test dossiers::tests::failed_artifact_copy_keeps_primary_and_reports_pending_file_residue ... ok
test dossiers::tests::failed_dossier_cleanup_keeps_primary_and_reports_residual_path ... ok
test dossiers::tests::imports_are_previewed_read_only_idempotent_and_keep_divergent_dossier_versions ... ok
test dossiers::tests::imports_legacy_work_artifacts_and_executions_and_keeps_unlinked_records_archived ... ok
test dossiers::tests::imports_real_project_production_to_a_temporary_desktop_copy_when_configured ... ok
test dossiers::tests::index_backup_cleanup_failure_keeps_published_index_and_returns_warning ... ok
test dossiers::tests::legacy_payload_reader_preserves_io_cause_and_keeps_bad_json_archivable ... ok
test dossiers::tests::lists_and_reads_allowlisted_documents_and_prompt_files ... ok
test dossiers::tests::project_dossier_creation_rejects_stale_registry_duplicate_links_and_title_mismatch ... ok
test dossiers::tests::project_dossier_creation_uses_max_index_and_folder_id_and_updates_native_index ... ok
test dossiers::tests::published_index_cleanup_warning_keeps_created_dossier ... ok
test dossiers::tests::rollback_preserves_primary_and_reports_restore_and_temp_cleanup_failures ... ok
test dossiers::tests::rollback_treats_missing_temporary_file_as_cleaned ... ok
test dossiers::tests::save_users_notes_refuses_to_race_a_dossier_import ... ok
test dossiers::tests::saves_users_notes_with_compare_and_swap_and_preserves_conflicting_text ... ok
test dynamic_text_cli_support::tests::exposes_the_six_web_templates_and_creates_bounded_cues ... ok
test dynamic_text_cli_support::tests::generated_exports_and_preflight_are_deterministic_for_a_draft ... ok
test dynamic_text_cli_support::tests::native_render_request_preserves_the_complete_template_and_project_scope ... ok
test dynamic_text_cli_support::tests::saves_srt_and_manifest_as_hashed_project_artifacts ... ok
test dynamic_text_cli_support::tests::template_switch_updates_default_title_and_theme ... ok
test dynamic_text_cli_support::tests::validates_and_registers_a_rendered_mp4_atomically ... ok
test editing_studio::audio_results::tests::audio_receipt_storage_is_optional_for_legacy_receipts ... ok
test editing_studio::audio_skills::audio_skills_tests::audio_skills_catalog_loads_all_skills ... ok
test editing_studio::broll_assembler::tests::discarded_preparation_removes_its_uncommitted_copy ... ok
test editing_studio::broll_assembler::tests::existing_destination_accepts_only_the_expected_regular_file ... ok
test editing_studio::broll_assembler::tests::fill_selection_uses_only_the_selected_in_out_interval ... ok
test editing_studio::broll_assembler::tests::partial_under_supply_stops_after_each_source_was_used_once ... ok
test editing_studio::broll_assembler::tests::planner_rejects_video_overlap_on_the_target_track ... ok
test editing_studio::broll_assembler::tests::source_discovery_advertises_only_inspectable_video_containers ... ok
test editing_studio::broll_assembler::tests::ten_long_sources_are_sampled_fairly_and_voice_cuts_follow_pause_ends ... ok
test editing_studio::broll_assembler::tests::three_short_sources_loop_without_consecutive_repeats_and_keep_margins ... ok
test editing_studio::code_artifacts_purge::tests::active_timeline_blocks_direct_delete_and_leaves_the_file_intact ... ok
test editing_studio::code_artifacts_purge::tests::directory_purge_refuses_nested_source_recipes ... ok
test editing_studio::code_artifacts_purge::tests::generated_media_and_code_sources_are_not_purgeable ... ok
test editing_studio::code_artifacts_purge::tests::live_purge_guard_rejects_dirty_saving_and_render_states ... ok
test editing_studio::code_artifacts_purge::tests::purge_rechecks_expected_fingerprint_after_journaling ... ok
test editing_studio::code_artifacts_purge::tests::purge_rechecks_live_state_before_deleting ... ok
test editing_studio::code_artifacts_purge::tests::successful_purge_records_intent_and_completion ... ok
test editing_studio::code_artifacts_purge::tests::verified_staging_directory_without_source_recipes_can_be_purged ... ok
test editing_studio::code_artifacts_scanner::tests::connect_code_outputs_links_same_production_subdir_without_generic_false_positives ... ok
test editing_studio::code_artifacts_scanner::tests::production_documents_with_draft_in_their_name_stay_protected ... ok
test editing_studio::code_artifacts_scanner::tests::project_generated_media_is_not_a_purge_candidate ... ok
test editing_studio::code_artifacts_scanner::tests::raw_media_sources_are_visible_but_never_purgeable ... ok
test editing_studio::code_artifacts_scanner::tests::scan_lists_fabrication_code_and_only_project_scoped_work ... ok
test editing_studio::code_artifacts_scanner::tests::strip_verbatim_prefix_normalizes_windows_extended_paths ... ok
test editing_studio::code_artifacts_scanner::tests::system_housekeeping_files_are_ignored_during_scan ... ok
test editing_studio::code_artifacts_scanner::tests::timeline_reconciliation_matches_assets_across_chronologies ... ok
test editing_studio::code_artifacts_scanner::tests::timeline_reconciliation_resolves_relative_asset_paths_and_directory_hashes ... ok
test editing_studio::code_artifacts_scanner::tests::work_scan_uses_project_slug_without_matching_generic_title_words ... ok
test editing_studio::code_motion::tests::accepts_local_deterministic_css_and_comments_and_svg_local_urls ... ok
test editing_studio::code_motion::tests::accepts_only_pinned_motion_gsap_and_three_runtimes ... ok
test editing_studio::code_motion::tests::normalizes_omitted_runtime_metadata_to_canonical_bundle ... ok
test editing_studio::code_motion::tests::rejects_mismatched_runtime_and_oversized_source ... ok
test editing_studio::code_motion::tests::rejects_network_and_implicit_clock ... ok
test editing_studio::composition::composition_asset_metadata_tests::inspected_image_metadata_reads_dimensions_from_the_file_probe ... ok
test editing_studio::composition::composition_asset_metadata_tests::inspected_video_metadata_keeps_rational_fps_and_portrait_dimensions ... ok
test editing_studio::composition::composition_asset_metadata_tests::inspected_video_metadata_rejects_a_codec_the_editor_cannot_transfer ... ok
test editing_studio::composition::tests::a_generic_track_accepts_video_image_text_and_audio_clips ... ok
test editing_studio::composition::tests::ae_compositing_effects_blends_masks_and_transform_groups_validate_and_round_trip ... ok
test editing_studio::composition::tests::aspect_ratio_rejects_empty_dimensions_and_produces_even_exact_canvases ... ok
test editing_studio::composition::tests::canvas_size_downscales_dci_4k_with_even_dimensions ... ok
test editing_studio::composition::tests::canvas_size_upscales_small_sources_to_renderable_dimensions ... ok
test editing_studio::composition::tests::clip_box_style_rejects_an_invalid_code_motion_spec ... ok
test editing_studio::composition::tests::composition_duration_includes_time_anchored_motion_endpoints ... ok
test editing_studio::composition::tests::composition_frame_rate_caps_unsupported_source_rates ... ok
test editing_studio::composition::tests::first_visual_media_only_adopts_the_default_unconfigured_canvas ... ok
test editing_studio::composition::tests::linked_groups_merge_mixed_clip_types_and_unlink_members ... ok
test editing_studio::composition::tests::narrative_sequences_reject_duplicate_ids_members_and_missing_clips ... ok
test editing_studio::composition::tests::older_composition_json_defaults_to_no_linked_groups_or_inferred_sequences ... ok
test editing_studio::composition::tests::pixijs_and_hyperframes_share_kinetic_headline_visual_tokens ... ok
test editing_studio::composition::tests::pixijs_and_hyperframes_share_supported_procedural_motion_patterns ... ok
test editing_studio::composition::tests::quiz_clips_support_exact_portrait_and_landscape_dimensions ... ok
test editing_studio::composition::tests::render_engine_round_trips_and_accepts_hyperframes ... ok
test editing_studio::composition::tests::schema7_composition_migrates_to_current_with_pixi_default_engine ... ok
test editing_studio::composition::tests::schema8_composition_migration_persists_an_existing_standard_ratio ... ok
test editing_studio::composition::tests::schema8_custom_canvas_remains_custom_and_is_not_replaced_by_first_media ... ok
test editing_studio::composition::tests::source_audio_mute_ids_default_for_legacy_compositions_and_round_trip ... ok
test editing_studio::composition::tests::stage_worlds_and_lights_parity_between_pixi_and_hyperframes ... ok
test editing_studio::composition_bake::tests::lock_heartbeat_preserves_owner_and_drop_removes_only_its_lock ... ok
test editing_studio::composition_bake::tests::malformed_or_oversized_receipts_are_invalid_cache_entries ... ok
test editing_studio::composition_bake::tests::queued_runner_messages_are_handed_over_once ... ok
test editing_studio::composition_store::tests::composition_save_links_and_unlinks_design_frames_with_duration_mirrors ... ok
test editing_studio::composition_store::tests::delete_composition_checked_enforces_revision_and_last_composition_inside_tx ... ok
test editing_studio::creative_system::tests::cost_profile_rejects_depth_text_above_its_layer_budget ... ok
test editing_studio::creative_system::tests::creative_direction_rejects_unknown_pack ... ok
test editing_studio::creative_system::tests::embedded_catalog_parses_and_passes_validation ... ok
test editing_studio::creative_system::tests::engine_capabilities_cover_all_element_kinds_in_v1 ... ok
test editing_studio::creative_system::tests::every_pack_and_demo_resolves_to_a_declared_direction ... ok
test editing_studio::creative_system::tests::legacy_creative_direction_defaults_to_balanced_profile ... ok
test editing_studio::creative_system::tests::motion_anchor_against_composition_resolves_known_references ... ok
test editing_studio::creative_system::tests::motion_anchor_rejects_minimum_signed_offset_without_overflow ... ok
test editing_studio::creative_system::tests::motion_budget_rejects_aggregate_key_node_and_element_overages ... ok
test editing_studio::creative_system::tests::motion_element_validation_rejects_bad_style_and_keys ... ok
test editing_studio::creative_system::tests::motion_time_anchor_cannot_exceed_composition_duration ... ok
test editing_studio::design::tests::correction_round_trip_requires_exact_board_approval_and_keeps_old_revisions ... ok
test editing_studio::image_sequencer::tests::asset_and_track_removal_helpers_preserve_sequencer_references ... ok
test editing_studio::image_sequencer::tests::composition_mutations_validate_transactionally ... ok
test editing_studio::image_sequencer::tests::decomposition_requires_at_least_one_assigned_image ... ok
test editing_studio::image_sequencer::tests::deleting_a_referenced_track_or_asset_is_rejected_before_commit ... ok
test editing_studio::image_sequencer::tests::equal_duration_preserves_manual_slots_and_distributes_the_remainder ... ok
test editing_studio::image_sequencer::tests::fixed_cadence_uses_cadence_and_stretches_the_last_automatic_slot ... ok
test editing_studio::image_sequencer::tests::invalid_manual_budget_leaves_timing_unchanged ... ok
test editing_studio::image_sequencer::tests::pruning_empty_template_tracks_keeps_a_sequencer_track ... ok
test editing_studio::image_sequencer::tests::render_support_rejects_layouts_and_styles_without_a_renderer ... ok
test editing_studio::image_sequencer::tests::schema_12_migrates_and_missing_field_defaults_empty ... ok
test editing_studio::image_sequencer::tests::schema_12_migration_preserves_a_populated_sequencer_collection ... ok
test editing_studio::image_sequencer::tests::schema_13_migration_normalizes_legacy_unrendered_sequencer_styles ... ok
test editing_studio::image_sequencer::tests::sequencer_instances_participate_in_shared_clip_queries ... ok
test editing_studio::image_sequencer::tests::voice_and_marker_cues_snap_automatic_boundaries_in_timeline_order ... ok
test editing_studio::image_sequencer::tests::voice_sync_without_cues_falls_back_to_equal_distribution ... ok
test editing_studio::media::tests::file_hash_stops_before_open_when_cancelled ... ok
test editing_studio::media::tests::frame_enumeration_stops_when_cancelled_before_parsing ... ok
test editing_studio::media::tests::header_probe_checks_cancellation_before_touching_the_path ... ok
test editing_studio::media::tests::header_probe_reads_duration_and_dimensions_without_a_frame_index ... ok
test editing_studio::media::tests::nearest_frame_uses_decoded_timestamps_and_prefers_earlier_ties ... ok
test editing_studio::motion_template_builder::tests::a_valid_selection_becomes_a_motion_manifest ... ok
test editing_studio::motion_template_builder::tests::graphic_layers_and_keyframes_are_preserved_with_graphic_backdrop ... ok
test editing_studio::motion_template_builder::tests::invalid_ids_empty_selections_and_media_layers_are_refused ... ok
test editing_studio::motion_template_builder::tests::too_many_tracks_and_too_long_selections_are_refused ... ok
test editing_studio::native_playback::audio::tests::a_bus_fader_scales_only_its_own_family ... ok
test editing_studio::native_playback::audio::tests::audio_plan_budget_counts_shared_chunks_once_and_rejects_overflow ... ok
test editing_studio::native_playback::audio::tests::audio_window_keeps_a_short_preroll_and_prefetches_before_the_end ... ok
test editing_studio::native_playback::audio::tests::duck_ramp_is_a_cosine_and_not_a_straight_line ... ok
test editing_studio::native_playback::audio::tests::duck_ramp_is_continuous_at_the_attack_and_release_boundaries ... ok
test editing_studio::native_playback::audio::tests::mix_frame_splits_the_buses_and_leaves_undeclared_music_at_full_level ... ok
test editing_studio::native_playback::audio::tests::mixer_applies_clip_gain_envelope_and_fades_without_interrupting_time ... ok
test editing_studio::native_playback::audio::tests::music_ducks_during_voiceover_and_restores_after_release ... ok
test editing_studio::native_playback::audio::tests::offset_clip_envelope_points_use_global_timeline_time ... ok
test editing_studio::native_playback::audio::tests::sample_plan_switches_segments_at_the_source_chunk_boundary ... ok
test editing_studio::native_playback::audio::tests::segment_cache_evicts_the_least_recently_used_key_at_its_budget ... ok
test editing_studio::native_playback::audio::tests::the_master_fader_scales_the_sum_and_leaves_bus_levels_pre_master ... ok
test editing_studio::native_playback::clock::tests::clock_is_stationary_until_first_device_output_buffer ... ok
test editing_studio::native_playback::clock::tests::pause_and_seek_rebase_the_audio_clock ... ok
test editing_studio::native_playback::engine::image_preview_tests::native_playback_does_not_abort_when_sequencer_has_unrendered_styles ... ok
test editing_studio::native_playback::engine::tests::native_quiz_preview_evaluates_opacity_position_and_scale_keyframes ... ok
test editing_studio::native_playback::engine::tests::native_video_preview_applies_crop_and_slow_zoom ... ok
test editing_studio::native_playback::engine::tests::quiz_blur_uses_the_nearest_visible_active_video_below_its_track ... ok
test editing_studio::native_playback::engine::tests::review_audio_signature_changes_when_media_hash_changes ... ok
test editing_studio::native_playback::engine::tests::seeking_outside_an_inflight_audio_window_cancels_that_worker ... ok
test editing_studio::native_playback::metering::tests::a_full_scale_stereo_tone_reads_its_energy_plus_the_k_offset ... ok
test editing_studio::native_playback::metering::tests::bus_levels_see_only_their_own_contribution ... ok
test editing_studio::native_playback::metering::tests::gating_pulls_the_integrated_toward_the_tone_not_the_silence ... ok
test editing_studio::native_playback::metering::tests::halving_the_amplitude_drops_loudness_by_six_decibels ... ok
test editing_studio::native_playback::metering::tests::k_weighting_cuts_sub_bass_and_boosts_brilliance ... ok
test editing_studio::native_playback::metering::tests::long_playback_bounds_the_history_and_declares_a_loudness_range ... ok
test editing_studio::native_playback::metering::tests::meter_refuses_an_unqualified_sample_rate ... ok
test editing_studio::native_playback::metering::tests::phase_correlation_separates_in_phase_and_inverted_stereo ... ok
test editing_studio::native_playback::metering::tests::reset_clears_every_accumulator ... ok
test editing_studio::native_playback::metering::tests::silence_reads_the_floor_instead_of_a_plausible_number ... ok
test editing_studio::native_playback::metering::tests::the_analysis_helper_measures_a_rendered_buffer_like_a_stream ... ok
test editing_studio::native_playback::metering::tests::the_shared_bridge_maps_infinite_loudness_onto_the_floor ... ok
test editing_studio::native_playback::metering::tests::the_shared_bridge_round_trips_a_snapshot ... ok
test editing_studio::native_playback::metering::tests::the_short_term_window_slides_instead_of_averaging_forever ... ok
test editing_studio::native_playback::metering::tests::true_peak_finds_the_inter_sample_peak_of_a_quarter_rate_sine ... ok
test editing_studio::native_playback::metering::tests::true_peak_measures_the_louder_channel_not_the_stereo_sum ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_ignores_native_presentation_changes ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_only_composition_starts_a_motion_cache_entry ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_range_covers_the_clip_and_ignores_an_unrelated_tail ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_source_changes_the_motion_cache_manifest ... ok
test editing_studio::native_playback::motion_cache::tests::hidden_disabled_or_non_solo_code_motion_does_not_start_a_cache ... ok
test editing_studio::native_playback::motion_cache::tests::motion_cache_range_covers_motion_and_ignores_unrelated_composition_tail ... ok
test editing_studio::native_playback::motion_cache::tests::motion_cache_range_is_snapped_to_whole_frames ... ok
test editing_studio::native_playback::motion_cache::tests::native_overlay_content_does_not_change_the_motion_cache_manifest ... ok
test editing_studio::native_playback::motion_cache::tests::quiz_only_composition_does_not_start_a_motion_cache ... ok
test editing_studio::native_playback::video::tests::alpha_webm_uses_the_software_video_decoder ... ok
test editing_studio::native_playback::video::tests::bounded_ring_drops_oldest_frames_and_keeps_newest ... ok
test editing_studio::native_playback::video::tests::rejects_zero_or_excessive_video_dimensions_before_allocating ... ok
test editing_studio::native_playback::video::tests::subtle_preview_look_is_part_of_the_decoder_filter_chain_only_when_enabled ... ok
test editing_studio::peak_profile::tests::a_bucket_always_holds_several_samples ... ok
test editing_studio::peak_profile::tests::a_cache_file_written_by_another_version_is_refused ... ok
test editing_studio::peak_profile::tests::a_pcm_file_larger_than_the_media_can_hold_is_refused ... ok
test editing_studio::peak_profile::tests::a_profile_survives_its_cache_file ... ok
test editing_studio::peak_profile::tests::a_tail_shorter_than_one_bucket_is_still_reported ... ok
test editing_studio::peak_profile::tests::a_truncated_cache_file_is_refused ... ok
test editing_studio::peak_profile::tests::buckets_stay_fine_for_short_media_and_bounded_for_long_media ... ok
test editing_studio::peak_profile::tests::each_bucket_keeps_the_loudest_sample_of_its_window ... ok
test editing_studio::peak_profile::tests::range_queries_cover_the_clip_and_clamp_to_the_profile ... ok
test editing_studio::peak_profile::tests::streaming_a_file_in_chunks_gives_the_same_profile_as_one_pass ... ok
test editing_studio::peak_profile::tests::the_cache_sits_next_to_the_imported_asset ... ok
test editing_studio::peak_profile::tests::the_pcm_budget_decides_the_read_rate ... ok
test editing_studio::peak_profile::tests::the_pcm_file_is_folded_while_it_is_read ... ok
test editing_studio::script_visuals::tests::legacy_candidate_defaults_new_metadata_fields ... ok
test editing_studio::script_visuals::tests::legacy_passage_defaults_visual_beat_spec_fields ... ok
test editing_studio::script_visuals::tests::legacy_placement_defaults_review_state_to_approved ... ok
test editing_studio::script_visuals::tests::legacy_word_cue_deserializes_without_timing ... ok
test editing_studio::script_visuals::tests::test_sync_script_visual_document_with_composition_and_preserve_decisions ... ok
test editing_studio::script_visuals::tests::validate_rejects_out_of_range_display_duration ... ok
test editing_studio::script_visuals::tests::validate_rejects_word_cue_outside_passage_timing ... ok
test editing_studio::script_visuals::tests::validate_rejects_word_cue_with_incomplete_timing ... ok
test editing_studio::script_visuals::tests::validate_rejects_word_cues_that_run_backwards_in_time ... ok
test editing_studio::script_visuals_check::script_visuals_check_tests::passes_diverse_animated_multi_medium_act ... ok
test editing_studio::script_visuals_check::script_visuals_check_tests::rejects_chevaline_wallpaper_6_assets_over_long_duration_and_static_images ... ok
test editing_studio::script_visuals_check::script_visuals_check_tests::rejects_transferred_static_image_clip_without_keyframes_or_motion ... ok
test editing_studio::script_visuals_edit::tests::confirm_passage_timing_clears_the_flag ... ok
test editing_studio::script_visuals_edit::tests::copy_visual_research_to_document_transfers_candidates_passages_and_placements ... ok
test editing_studio::script_visuals_edit::tests::create_placement_rejects_a_duplicate_candidate ... ok
test editing_studio::script_visuals_edit::tests::every_catalogued_operation_deserializes ... ok
test editing_studio::script_visuals_edit::tests::invalid_bounds_leave_the_document_untouched ... ok
test editing_studio::script_visuals_edit::tests::passage_timing_propagates_only_to_matching_placements ... ok
test editing_studio::script_visuals_edit::tests::refresh_voice_reference_requires_voiceover_and_flags_timing_changes ... ok
test editing_studio::script_visuals_edit::tests::replace_candidate_relagates_old_and_shortens_on_short_video ... ok
test editing_studio::script_visuals_edit::tests::review_state_transitions_are_direct ... ok
test editing_studio::script_visuals_edit::tests::set_visual_spec_and_split_passage_into_beats_preserve_script_and_timing ... ok
test editing_studio::script_visuals_store::agent_import_tests::agent_import_receipt_is_atomic_and_replayable ... ok
test editing_studio::script_visuals_store::agent_import_tests::operation_pages_keep_recovery_rows_separate_from_the_full_archive ... ok
test editing_studio::script_visuals_store::agent_import_tests::receipt_history_pages_use_timestamp_and_id_without_skipping_rows ... ok
test editing_studio::script_visuals_store::agent_import_tests::script_visual_document_identity_does_not_decode_payload_json ... ok
test editing_studio::script_visuals_store::agent_import_tests::script_visual_document_load_rejects_oversize_json_before_deserialization ... ok
test editing_studio::script_visuals_store::agent_import_tests::script_visual_documents_are_isolated_per_chronology ... ok
test editing_studio::script_visuals_transfer::frame_snap_tests::half_frame_rounding_is_deterministic_and_has_no_cumulative_drift ... ok
test editing_studio::script_visuals_transfer::frame_snap_tests::rejects_negative_time_and_invalid_frame_rates ... ok
test editing_studio::script_visuals_transfer::frame_snap_tests::snaps_to_exact_integer_and_rational_frame_rates ... ok
test editing_studio::script_visuals_transfer::placement_review_tests::only_approved_visual_placements_can_transfer ... ok
test editing_studio::skill_catalog::tests::audio_merge_hides_legacy_text_skill_copies ... ok
test editing_studio::skill_catalog::tests::built_in_skill_ids_are_owned_by_one_window ... ok
test editing_studio::skill_catalog::tests::catalog_customizations_round_trip_through_json_settings ... ok
test editing_studio::skill_catalog::tests::custom_skill_is_added_and_persistently_removed_from_catalog_state ... ok
test editing_studio::skill_catalog::tests::edited_builtin_is_overridden_and_permanently_hidden ... ok
test editing_studio::skill_catalog::tests::foreign_skill_ids_stay_out_of_every_non_owner_catalog ... ok
test editing_studio::skills_edit::tests::create_update_soft_delete_restore_and_hard_delete_run_on_every_section ... ok
test editing_studio::skills_edit::tests::every_section_exposes_a_non_empty_base_catalog ... ok
test editing_studio::skills_edit::tests::generated_ids_are_unique_and_slugged ... ok
test editing_studio::skills_edit::tests::skill_input_requires_every_mandatory_field ... ok
test editing_studio::skills_edit::tests::update_and_deletes_reject_an_unknown_or_foreign_skill_id ... ok
test editing_studio::stage_director::tests::action_continuity_before_entrance_and_after_zoom_push ... ok
test editing_studio::stage_director::tests::action_delta_evaluates_rise_in_and_zoom_push ... ok
test editing_studio::stage_director::tests::behind_characters_resolves_below_min_character_z ... ok
test editing_studio::stage_director::tests::camera_interpolation_uses_unified_easing ... ok
test editing_studio::stage_director::tests::dof_blur_respects_all_sharp_and_aperture ... ok
test editing_studio::stage_director::tests::unified_easing_endpoints_and_monotonic_smooth ... ok
test editing_studio::stage_director::tests::validate_rejects_duplicate_action_id ... ok
test editing_studio::stage_puppet::tests::compute_rig_from_alpha_grid_detects_silhouette_bounds ... ok
test editing_studio::stage_puppet::tests::evaluate_puppet_action_delta_computes_head_tilt_and_lean_in ... ok
test editing_studio::stage_puppet::tests::stage_puppet_parity_between_pixi_and_hyperframes ... ok
test editing_studio::stage_puppet::tests::validate_character_rig_accepts_default_and_rejects_out_of_bounds ... ok
test editing_studio::stage_worlds::tests::catalog_has_8_canonical_worlds ... ok
test editing_studio::stage_worlds::tests::evaluate_stage_light_at_interpolates_and_clamps ... ok
test editing_studio::stage_worlds::tests::validate_rejects_unknown_world_and_too_many_lights ... ok
test editing_studio::store::tests::active_project_resolves_from_canonical_files_when_worktree_cache_is_empty ... ok
test editing_studio::store::tests::complete_composition_list_uses_stable_creation_order_and_persists_primary_order ... ok
test editing_studio::store::tests::composition_load_rejects_oversize_json_before_deserialization ... ok
test editing_studio::store::tests::composition_pages_use_a_stable_keyset_and_preserve_all_rows ... ok
test editing_studio::store::tests::composition_text_audio_survives_save_reload_and_rejects_stale_revision ... ok
test editing_studio::store::tests::review_batch_requires_an_exact_new_frame_and_only_user_resolves ... ok
test editing_studio::template_catalog_db::tests::fts5_falls_back_to_or_query_when_strict_and_returns_empty ... ok
test editing_studio::template_catalog_db::tests::fts5_indexes_and_searches_thousands_style_templates_with_pagination ... ok
test editing_studio::template_catalog_db::tests::linked_skill_digest_covers_markdown_and_canonical_rules ... ok
test editing_studio::template_catalog_db::tests::migration_from_schema_v1_rebuilds_cleanly_to_v2 ... ok
test editing_studio::template_catalog_db::tests::sync_detects_version_bump_and_skill_edit_for_same_template_id ... ok
test editing_studio::template_macro::tests::apply_template_component_poses_one_brick_without_its_backdrop ... ok
test editing_studio::template_macro::tests::apply_template_component_rejects_unknown_bricks_and_locked_targets ... ok
test editing_studio::template_macro::tests::consecutive_template_insertions_fill_more_than_32_tracks ... ok
test editing_studio::template_macro::tests::downgrade_instance_from_v2_to_v1_is_rejected ... ok
test editing_studio::template_macro::tests::fable_css_wave_card_uses_native_graphics_and_editable_text_without_media_assets ... ok
test editing_studio::template_macro::tests::integer_parameters_can_fill_a_text_template ... ok
test editing_studio::template_macro::tests::invalid_quiz_parameters_leave_the_composition_unchanged ... ok
test editing_studio::template_macro::tests::motion_template_update_preserves_collapsed_state_and_hidden_backdrop ... ok
test editing_studio::template_macro::tests::motion_templates_apply_in_both_ratios_with_supported_procedural_patterns ... ok
test editing_studio::template_macro::tests::motion_templates_are_bounded_decomposable_and_support_both_ratios ... ok
test editing_studio::template_macro::tests::optional_asset_with_placeholder_box_fallback_creates_graphic_placeholder ... ok
test editing_studio::template_macro::tests::pooled_track_reuses_a_template_track_outside_its_occupancy ... ok
test editing_studio::template_macro::tests::prune_empty_template_tracks_keeps_referenced_and_occupied_tracks ... ok
test editing_studio::template_macro::tests::quiz_template_inserts_native_clips_in_one_linked_macro ... ok
test editing_studio::template_macro::tests::quiz_template_recipe_keeps_vertical_layout_and_preserves_manual_keyframes ... ok
test editing_studio::template_macro::tests::quiz_template_still_rejects_unsupported_aspect_ratios_without_mutation ... ok
test editing_studio::template_macro::tests::template_update_removes_a_split_suffix_from_the_original_macro_role ... ok
test editing_studio::template_macro::tests::template_update_reuses_clip_ids_and_keeps_omitted_parameters ... ok
test editing_studio::template_macro::tests::title_card_basic_keeps_its_portrait_layout ... ok
test editing_studio::template_macro::tests::track_pooling_allows_dropping_many_templates_with_compact_tracks ... ok
test editing_studio::template_macro::tests::unknown_procedural_motion_patterns_are_rejected ... ok
test editing_studio::template_macro::tests::upgrade_instance_from_v1_to_v2_preserves_compatible_parameters_and_manual_text ... ok
test editing_studio::template_macro::tests::vector_rig_bezier_and_auto_shrink_compile_cleanly ... ok
test editing_studio::template_manifest::tests::fable_css_wave_card_v3_validates_against_schema_and_rust_rules ... ok
test editing_studio::template_manifest::tests::linked_skill_pin_is_optional_but_requires_version_and_valid_digest ... ok
test editing_studio::template_manifest::tests::manifest_accepts_subsecond_and_microsecond_duration_contract ... ok
test editing_studio::template_manifest::tests::quiz_catalog_bundles_three_responsive_templates_for_both_canvas_ratios ... ok
test editing_studio::template_playbook::tests::builtin_motion_collection_compiles_all_six_scenes_with_numbered_title_badges ... ok
test editing_studio::template_playbook::tests::catalog_visible_manifests_hides_bundled_members_and_exposes_collection ... ok
test editing_studio::template_playbook::tests::every_fable_text_parameter_reaches_a_native_clip ... ok
test editing_studio::template_playbook::tests::fable_playbook_inserts_seven_editable_scenes_in_one_group ... ok
test editing_studio::template_playbook::tests::playbook_supports_exact_microsecond_beats_like_1_6s ... ok
test editing_studio::template_playbook::tests::unavailable_playbook_member_does_not_hide_working_scenes ... ok
test editing_studio::template_timing::tests::from_end_keeps_300ms_outro_fixed_when_stretched ... ok
test editing_studio::template_timing::tests::from_start_keeps_220ms_intro_fixed_when_1_6s_stretches_to_4s ... ok
test editing_studio::template_timing::tests::keyframe_collision_on_short_clip_keeps_monotonic_frames ... ok
test editing_studio::template_timing::tests::proportional_clip_span_is_backwards_compatible ... ok
test editing_studio::template_timing::tests::stretch_anchors_both_edges_and_clamps_safely_on_shrink ... ok
test editing_studio::text_audio::tests::a_bus_gain_edit_persists_and_stays_inside_the_console_limits ... ok
test editing_studio::text_audio::tests::add_text_clip_creates_clip_and_treatment_atomically ... ok
test editing_studio::text_audio::tests::add_text_clip_refuses_same_id_without_overwriting ... ok
test editing_studio::text_audio::tests::add_text_clip_with_mismatched_treatment_is_atomic_for_single_edits ... ok
test editing_studio::text_audio::tests::animation_batch_is_atomic_when_one_animation_is_invalid ... ok
test editing_studio::text_audio::tests::audio_envelope_points_outside_the_audible_clip_range_are_reported ... ok
test editing_studio::text_audio::tests::build_recipe_animations_produces_expected_keys_for_all_recipes ... ok
test editing_studio::text_audio::tests::build_recipe_edits_frame_reveal_adds_frame_treatment ... ok
test editing_studio::text_audio::tests::changed_passage_source_requires_review ... ok
test editing_studio::text_audio::tests::composition_deserialization_rejects_aggregate_motion_overages_early ... ok
test editing_studio::text_audio::tests::diagnostics_report_estimated_and_dangling_references ... ok
test editing_studio::text_audio::tests::french_multiline_script_round_trips_and_preserves_unchanged_passages ... ok
test editing_studio::text_audio::tests::generate_clips_from_manual_script_creates_text_clips_and_synchronized_passages ... ok
test editing_studio::text_audio::tests::motion_elements_and_creative_direction_round_trip_and_validate ... ok
test editing_studio::text_audio::tests::older_passage_documents_default_timeline_review_fields ... ok
test editing_studio::text_audio::tests::operation_batches_roll_back_prior_script_changes_when_a_later_edit_fails ... ok
test editing_studio::text_audio::tests::passage_upsert_keeps_pending_timeline_dependencies_until_explicit_review ... ok
test editing_studio::text_audio::tests::reconcile_script_live_updates_in_place_inserts_deletes_and_ripples ... ok
test editing_studio::text_audio::tests::remove_text_clip_cleans_dependents_and_flags_linked_passages ... ok
test editing_studio::text_audio::tests::remove_text_clip_refuses_sequence_members ... ok
test editing_studio::text_audio::tests::review_records_require_the_examined_saved_revision_and_reopen_reviewed_passages ... ok
test editing_studio::text_audio::tests::script_autoclip_appends_after_voiceover_narration ... ok
test editing_studio::text_audio::tests::script_autoclip_does_not_ripple_generated_clips_on_locked_tracks ... ok
test editing_studio::text_audio::tests::script_autoclip_materializes_manual_script_chronologically ... ok
test editing_studio::text_audio::tests::script_autoclip_preserves_newline_until_text_is_entered ... ok
test editing_studio::text_audio::tests::script_autoclip_reestimates_duration_while_text_grows ... ok
test editing_studio::text_audio::tests::script_autoclip_resizes_and_ripples_following_generated_lines ... ok
test editing_studio::text_audio::tests::script_autoclip_respects_locked_sources_and_rejects_locked_edits_atomically ... ok
test editing_studio::text_audio::tests::set_creative_direction_is_validated_and_saved_atomically ... ok
test editing_studio::text_audio::tests::sync_text_audio_from_all_tracks_orders_clips_across_multiple_tracks ... ok
test editing_studio::text_audio::tests::text_audio_v2_defaults_creative_and_motion_fields_for_older_documents ... ok
test editing_studio::text_audio::tests::update_text_clip_requires_an_existing_clip ... ok
test editing_studio::text_audio_proposals::tests::apply_proposal_to_switches_engine_and_stays_atomic ... ok
test editing_studio::text_audio_proposals::tests::dry_run_leaves_composition_unchanged_on_failure ... ok
test editing_studio::text_audio_proposals::tests::ensure_revision_current_refuses_stale_base ... ok
test editing_studio::text_audio_proposals::tests::preview_window_centers_passage_and_clamps_to_duration ... ok
test editing_studio::text_audio_proposals::tests::proposal_set_round_trips_through_serde ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_accepts_comparable_partitions ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_refuses_agent_supplied_previews ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_refuses_duplicate_rendered_results ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_refuses_wrong_target_or_duplicates ... ok
test editing_studio::text_motion_templates::motion_skills_catalog_tests::motion_skills_catalog_loads_all_skills_with_md_and_json ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_export_dry_run_creates_no_file ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_export_from_base64_writes_jpg_and_sanitizes_name ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_export_from_source_image_writes_1280x720_png_with_sha256 ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_request_validation_rejects_bad_schema_and_bounds ... ok
test editing_studio::timeline_edit::lot2_tests::add_text_clip_rejects_unknown_track_locked_track_and_reused_id ... ok
test editing_studio::timeline_edit::lot2_tests::add_text_clip_uses_the_preset_defaults_then_applies_overrides ... ok
test editing_studio::timeline_edit::lot2_tests::ae_compositing_edits_apply_to_text_and_manage_transform_groups ... ok
test editing_studio::timeline_edit::lot2_tests::duplicate_clip_copies_presentation_settings_and_regenerates_keyframes ... ok
test editing_studio::timeline_edit::lot2_tests::duplicate_clip_defaults_to_source_end_and_refuses_video_overlap ... ok
test editing_studio::timeline_edit::lot2_tests::duplicate_text_clip_copies_the_treatment_and_duplicate_image_drops_the_frame_link ... ok
test editing_studio::timeline_edit::lot2_tests::link_and_unlink_clip_groups_follow_the_studio_rules ... ok
test editing_studio::timeline_edit::lot2_tests::lot2_variants_decode_from_the_documented_json ... ok
test editing_studio::timeline_edit::lot2_tests::render_engine_edit_roundtrips_and_validates ... ok
test editing_studio::timeline_edit::lot2_tests::set_audio_clip_updates_fields_and_keeps_fades_inside_the_clip ... ok
test editing_studio::timeline_edit::lot2_tests::update_text_clip_requires_a_field_and_can_clear_the_card ... ok
test editing_studio::timeline_edit::lot3_tests::assemble_video_ab_uses_snake_case_options_and_the_existing_assembler ... ok
test editing_studio::timeline_edit::lot3_tests::image_sequencer_add_rejects_non_images_and_locked_tracks_without_mutation ... ok
test editing_studio::timeline_edit::lot3_tests::image_sequencer_add_update_and_slot_operations_are_atomic ... ok
test editing_studio::timeline_edit::tests::a_single_member_sequence_can_move_on_the_timeline ... ok
test editing_studio::timeline_edit::tests::anchored_text_audio_clip_cannot_be_retimed_as_a_sequence_member ... ok
test editing_studio::timeline_edit::tests::assemble_video_ab_timeline_edit_applies_and_validates_atomically ... ok
test editing_studio::timeline_edit::tests::clip_disable_rejects_empty_and_unknown_selection ... ok
test editing_studio::timeline_edit::tests::clip_disable_toggle_roundtrips_and_follows_split_and_delete ... ok
test editing_studio::timeline_edit::tests::delete_ripple_defaults_to_false_in_agent_json ... ok
test editing_studio::timeline_edit::tests::delete_track_with_clips_removes_track_and_all_associated_clips ... ok
test editing_studio::timeline_edit::tests::delete_track_with_text_passages_exceeding_remaining_duration_prunes_passages_and_validates ... ok
test editing_studio::timeline_edit::tests::deleting_the_last_clip_keeps_its_track_until_explicit_deletion ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_keeps_existing_audio_and_reports_actual_playhead_start ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_places_voiceover_at_the_playhead_on_an_unlocked_track ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_a_duplicate_media_id ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_a_locked_track_without_mutating_composition ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_a_missing_track ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_nonpositive_duration_without_mutation ... ok
test editing_studio::timeline_edit::tests::editing_a_linked_clip_is_rejected_when_another_group_track_is_locked ... ok
test editing_studio::timeline_edit::tests::extract_video_audio_adds_synced_clip_and_silences_source ... ok
test editing_studio::timeline_edit::tests::extract_video_audio_keeps_the_timeline_slot_of_a_sped_up_clip ... ok
test editing_studio::timeline_edit::tests::extract_video_audio_rejects_non_video_and_duplicate_ids ... ok
test editing_studio::timeline_edit::tests::failed_sequence_moves_leave_the_composition_unchanged ... ok
test editing_studio::timeline_edit::tests::fixed_cadence_trim_changes_suffix_without_dropping_slots_or_assets ... ok
test editing_studio::timeline_edit::tests::fixed_cadence_trim_preserves_manual_slots ... ok
test editing_studio::timeline_edit::tests::image_sequencer_boundary_moves_only_between_adjacent_slots ... ok
test editing_studio::timeline_edit::tests::image_sequencer_left_trim_preserves_the_exit_and_inner_slot_boundaries ... ok
test editing_studio::timeline_edit::tests::image_sequencer_move_transfer_and_delete_preserve_assets ... ok
test editing_studio::timeline_edit::tests::image_sequencer_trim_respects_equal_marker_and_voice_sync ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_adjusts_start_time_when_overlapping_existing_voiceover ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_places_voiceover_and_preserves_narration_text ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_rejects_locked_track_without_modifying_composition ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_rejects_nonexistent_track_without_modifying_composition ... ok
test editing_studio::timeline_edit::tests::invalid_trim_and_video_overlap_leave_composition_unchanged ... ok
test editing_studio::timeline_edit::tests::locked_tracks_reject_clip_edits_and_locked_destinations_reject_transfers ... ok
test editing_studio::timeline_edit::tests::moving_a_linked_clip_marks_its_passage_for_review_even_if_times_still_overlap ... ok
test editing_studio::timeline_edit::tests::moving_a_sequence_member_changes_track_and_preserves_linked_offsets ... ok
test editing_studio::timeline_edit::tests::quiz_clip_can_move_without_unpacking ... ok
test editing_studio::timeline_edit::tests::replace_clip_asset_enforces_kind_and_media_bounds ... ok
test editing_studio::timeline_edit::tests::replace_clip_asset_rebinds_only_the_target_clip ... ok
test editing_studio::timeline_edit::tests::replace_clip_asset_scales_the_slot_with_the_playback_rate ... ok
test editing_studio::timeline_edit::tests::ripple_delete_preserves_video_fit_mode_on_new_video_suffixes ... ok
test editing_studio::timeline_edit::tests::ripple_delete_propagates_source_audio_mute_to_new_video_suffixes ... ok
test editing_studio::timeline_edit::tests::ripple_delete_removes_contained_text_and_splits_crossing_text ... ok
test editing_studio::timeline_edit::tests::ripple_delete_removes_interval_from_continuous_music_and_maps_source_suffix ... ok
test editing_studio::timeline_edit::tests::ripple_delete_trims_audio_clips_on_each_interval_edge_and_clamps_fades ... ok
test editing_studio::timeline_edit::tests::ripple_edit_with_sequencer_is_rejected_atomically ... ok
test editing_studio::timeline_edit::tests::sequence_add_appends_and_reorder_reflows_without_changing_source_or_keys ... ok
test editing_studio::timeline_edit::tests::sequence_add_rejects_collisions_and_reorder_moves_a_linked_overlay ... ok
test editing_studio::timeline_edit::tests::sequence_members_keep_their_layers_and_existing_edits_cannot_break_the_order ... ok
test editing_studio::timeline_edit::tests::sequence_reorder_keeps_unchanged_locked_members_and_links_in_place ... ok
test editing_studio::timeline_edit::tests::set_bounds_validates_the_complete_final_range_atomically ... ok
test editing_studio::timeline_edit::tests::simultaneous_text_clips_with_same_role_across_tracks_never_block_timeline_edits ... ok
test editing_studio::timeline_edit::tests::source_audio_mute_survives_split_and_is_removed_with_a_deleted_segment ... ok
test editing_studio::timeline_edit::tests::split_preserves_source_mapping_and_creates_second_clip ... ok
test editing_studio::timeline_edit::tests::splitting_a_linked_clip_keeps_both_segments_in_the_group ... ok
test editing_studio::timeline_edit::tests::splitting_a_sequence_member_inserts_its_suffix_into_the_same_order ... ok
test editing_studio::timeline_edit::tests::splitting_quiz_clip_returns_atomic_error_without_mutating_composition ... ok
test editing_studio::timeline_edit::tests::text_overlap_on_same_track_auto_stacks_onto_a_free_lane_without_error ... ok
test editing_studio::timeline_edit::tests::track_state_and_metadata_edits_succeed_even_when_text_clips_overlap ... ok
test editing_studio::timeline_edit::tests::trim_and_move_keep_source_offset_and_timeline_position_separate ... ok
test editing_studio::timeline_edit::tests::trim_set_bounds_and_delete_reflow_only_the_sequence_members ... ok
test editing_studio::timeline_edit::tests::trimming_a_linked_audio_source_marks_its_passage_for_review ... ok
test editing_studio::timeline_edit::tests::video_ab_accepts_unaligned_timeline_bounds_and_preserves_source_offsets ... ok
test editing_studio::timeline_edit::tests::video_ab_allows_reversed_roles_and_keeps_the_earlier_pair_position ... ok
test editing_studio::timeline_edit::tests::video_ab_allows_two_occurrences_of_the_same_media_and_keeps_pair_position ... ok
test editing_studio::timeline_edit::tests::video_ab_asymmetric_pattern_alternates_with_custom_durations ... ok
test editing_studio::timeline_edit::tests::video_ab_checks_clip_limit_before_splitting ... ok
test editing_studio::timeline_edit::tests::video_ab_crescendo_pattern_decreases_block_durations ... ok
test editing_studio::timeline_edit::tests::video_ab_keep_audio_a_preserves_audio_on_a_and_mutes_b ... ok
test editing_studio::timeline_edit::tests::video_ab_keeps_long_tail_in_three_second_blocks_after_one_source_ends ... ok
test editing_studio::timeline_edit::tests::video_ab_keeps_partial_source_segments_within_the_original_asset_bounds ... ok
test editing_studio::timeline_edit::tests::video_ab_keeps_partial_tail_blocks_source_in_and_playback_rates ... ok
test editing_studio::timeline_edit::tests::video_ab_preserves_cubic_keyframes_across_frame_aligned_splits ... ok
test editing_studio::timeline_edit::tests::video_ab_preserves_exact_pair_bounds_with_fractional_composition_cadence ... ok
test editing_studio::timeline_edit::tests::video_ab_rejects_ineligible_pairs_without_partial_mutation ... ok
test editing_studio::timeline_edit::tests::video_ab_rejects_missing_media_without_mutating_the_composition ... ok
test editing_studio::timeline_edit::tests::video_ab_six_second_sources_alternate_without_changing_duration_or_audio ... ok
test editing_studio::timeline_edit_lot1::tests::asset_cascade_prunes_cross_track_linked_groups ... ok
test editing_studio::timeline_edit_lot1::tests::asset_cascade_requires_consent_and_removes_references ... ok
test editing_studio::timeline_edit_lot1::tests::creative_cost_profile_can_be_changed ... ok
test editing_studio::timeline_edit_lot1::tests::design_ripple_shifts_later_v1_text_and_sequencers ... ok
test editing_studio::timeline_edit_lot1::tests::design_roll_start_rejects_impossible_previous_minimum_without_panicking ... ok
test editing_studio::timeline_edit_lot1::tests::design_roll_start_uses_nearest_neighbor_and_preserves_previous_minimum ... ok
test editing_studio::timeline_edit_lot1::tests::design_trim_rejects_existing_design_overlap_atomically ... ok
test editing_studio::timeline_edit_lot1::tests::design_trims_keep_minimums_and_manual_timing ... ok
test editing_studio::timeline_edit_lot1::tests::frame_rate_and_dimensions_are_validated_atomically ... ok
test editing_studio::timeline_edit_lot1::tests::track_copy_and_duplicate_are_atomic_and_support_requested_ids ... ok
test editing_studio::timeline_edit_lot1::tests::update_image_clip_distinguishes_omitted_null_and_value_fields ... ok
test editing_studio::timeline_edit_lot1::tests::update_image_clip_rejects_locked_tracks_and_overlaps ... ok
test editing_studio::timeline_edit_lot2::tests::collapse_toggles_once_and_refuses_unknown_instances ... ok
test editing_studio::timeline_edit_lot2::tests::extracting_a_component_keeps_its_layers_free ... ok
test editing_studio::timeline_edit_lot2::tests::extracting_or_removing_a_component_prunes_generated_keyframe_ids ... ok
test editing_studio::timeline_edit_lot2::tests::isolation_keeps_one_component_and_refuses_locked_tracks_atomically ... ok
test editing_studio::timeline_edit_lot2::tests::removing_a_component_withdraws_its_layers_and_empty_track ... ok
test editing_studio::timeline_edit_lot2::tests::removing_an_instance_withdraws_every_layer_and_track ... ok
test editing_studio::timeline_edit_lot2::tests::timeline_edits_delegate_to_the_shared_mutations ... ok
test editing_studio::timeline_images::tests::filter_by_track_visibility_query_and_sort ... ok
test editing_studio::timeline_images::tests::inventory_lists_clips_and_filled_sequencer_slots_chronologically ... ok
test editing_studio::timeline_images::tests::summaries_count_images_and_videos_per_track ... ok
test editing_studio::timeline_recap::tests::a_teaser_needs_three_shots ... ok
test editing_studio::timeline_recap::tests::an_abandoned_teaser_folder_leaves_nothing_behind ... ok
test editing_studio::timeline_recap::tests::config_only_offers_measured_durations ... ok
test editing_studio::timeline_recap::tests::flash_zapping_caps_the_shot_count_and_video_probes_are_median ... ok
test editing_studio::timeline_recap::tests::flash_zapping_samples_evenly_when_rushs_exceed_its_limit ... ok
test editing_studio::timeline_recap::tests::frame_extraction_honours_a_cancellation ... ok
test editing_studio::timeline_recap::tests::hidden_tracks_never_reach_the_teaser ... ok
test editing_studio::timeline_recap::tests::mixed_rushs_plan_every_shot_of_the_style ... ok
test editing_studio::timeline_recap::tests::selected_scope_keeps_only_picked_clips_and_rejects_a_hidden_one ... ok
test editing_studio::timeline_recap::tests::specific_track_must_be_visible ... ok
test editing_studio::timeline_recap_render::tests::a_nine_cell_mosaic_lays_out_a_full_grid ... ok
test editing_studio::timeline_recap_render::tests::a_teaser_without_effects_has_no_audio_clips ... ok
test editing_studio::timeline_recap_render::tests::a_teaser_without_effects_stays_silent ... ok
test editing_studio::timeline_recap_render::tests::composed_teaser_is_a_valid_hyperframes_document ... ok
test editing_studio::timeline_recap_render::tests::cue_duration_never_runs_into_the_next_effect ... ok
test editing_studio::timeline_recap_render::tests::dynamic_mosaic_builds_a_grid_then_hands_the_frame_to_the_centre_cell ... ok
test editing_studio::timeline_recap_render::tests::each_style_brings_its_own_sound_design ... ok
test editing_studio::timeline_recap_render::tests::every_style_keeps_its_animations_inside_their_own_clips ... ok
test editing_studio::timeline_recap_render::tests::filmstrip_slide_shares_one_band_and_travels_left ... ok
test editing_studio::timeline_recap_render::tests::filmstrip_ticks_once_per_cell_as_it_crosses_the_centre ... ok
test editing_studio::timeline_recap_render::tests::flash_zapping_cuts_from_cell_to_cell_without_overlap ... ok
test editing_studio::timeline_recap_render::tests::investigation_cards_tilt_then_close_on_a_white_flash ... ok
test editing_studio::timeline_recap_render::tests::missing_frames_stop_the_recipe_before_any_render ... ok
test editing_studio::timeline_recap_render::tests::perforation_overlay_is_drawn_around_the_visible_band ... ok
test editing_studio::timeline_recap_render::tests::sound_effects_are_truncated_before_the_next_cue_on_the_shared_track ... ok
test editing_studio::timeline_recap_render::tests::teaser_range_is_snapped_to_whole_frames ... ok
test editing_studio::timeline_recap_render::tests::waypoints_collapsing_on_one_frame_keep_the_final_value ... ok
test editing_studio::tts_catalog::tests::test_allowed_voices_count_is_fifteen ... ok
test editing_studio::tts_catalog::tests::test_default_voices_for_all_six_languages ... ok
test editing_studio::tts_catalog::tests::test_fifteen_voice_resolutions ... ok
test editing_studio::tts_catalog::tests::test_french_voices_by_region ... ok
test editing_studio::tts_catalog::tests::test_henri_and_forbidden_voices_excluded ... ok
test editing_studio::vector_rig::grid_wave_tests::omitted_grid_wave_controls_preserve_legacy_defaults ... ok
test editing_studio::vector_rig::grid_wave_tests::validates_and_flattens_path_with_trim_ranges ... ok
test editing_studio::video_capture::tests::format_timecode_works_correctly ... ok
test editing_studio::video_montage_skills::video_montage_skills_tests::video_montage_skills_catalog_loads_all_skills ... ok
test editing_studio::visual_research_skills::visual_research_skills_tests::visual_research_skills_catalog_loads_all_skills ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::capcut_captions_get_a_dedicated_text_track_and_native_clips ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::capcut_import_rejects_a_composition_at_the_track_limit ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::invalid_capcut_caption_batch_does_not_produce_a_candidate ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::repeated_capcut_imports_allocate_distinct_track_ids_and_names ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::an_empty_successful_load_creates_a_clean_in_memory_montage ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::blocked_chronology_switch_explains_the_pending_media_operation ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::capcut_insertion_separates_video_text_and_audio_onto_dedicated_tracks_without_overlap ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::chronology_deletes_are_serialized_and_explain_the_pending_operation ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::chronology_rename_duplicate_pin_and_delete_preserve_invariants ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::clicking_new_chronology_creates_chronologie_02_shares_project_assets_and_switches_tabs ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::completed_chronology_delete_clears_only_transient_wait_errors ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::external_composition_sync_cannot_restore_a_pending_deletion ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::failed_initial_montage_save_keeps_it_active_before_creating_the_next_chronology ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::locked_selected_track_does_not_block_media_import_or_default_text_addition ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::switching_chronologies_during_a_save_keeps_newer_edits_on_the_previous_tab ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::track_actions_insert_tracks_immediately_above_and_below_the_reference ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::attributes_move_from_a_video_to_an_image_without_touching_the_media ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::attributes_skip_locked_tracks_and_incompatible_kinds ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::copy_and_paste_attributes_transfers_effects_variations_and_keyframes ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::copy_captures_presentation_speed_variations_and_disabled_state ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::copy_cut_paste_preserves_multi_clip_offsets_and_generates_new_ids ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::cut_copies_then_removes_and_paste_brings_the_clip_back ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::disable_clip_toggles_state_and_persists_across_split ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::disabled_clips_survive_a_copy_and_paste_cycle ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::duplicate_inserts_after_the_selection_and_restores_the_clipboard ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::duplicate_keeps_source_track_even_when_another_track_is_selected ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::extend_stops_at_the_neighbour_and_at_the_end_of_the_source_file ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::extract_audio_creates_a_dedicated_track_when_nothing_is_free ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::extract_audio_uses_a_free_audio_track_and_silences_the_source ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::file_location_needs_a_referenced_media_clip ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::group_and_ungroup_round_trip_on_the_selection ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::narrative_sequence_keeps_timeline_order_and_links_multi_track_selections ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_at_the_playhead_rebuilds_the_clip_with_fresh_identities ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_attributes_clears_variations_that_were_disabled_on_source ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_moves_to_the_next_free_slot_instead_of_overlapping ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_restores_relative_offsets_and_links_across_several_items ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_without_content_reports_an_empty_clipboard ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::replace_single_clip_asset_does_not_mutate_sibling_clips_sharing_old_asset ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::replacement_intent_only_targets_media_clips ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::scene_split_drops_a_frame_apart_candidate_and_refuses_locked_clips ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::scene_split_snaps_absolute_source_times_onto_the_timeline ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::selection_order_follows_the_timeline_and_drops_ghosts ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::sequence_from_a_single_track_does_not_force_a_link ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::toggle_reactivates_only_a_fully_disabled_selection ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_brick_outside_the_gabarit_is_refused ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_brick_visibility_toggle_only_touches_its_own_track ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_folded_gabarit_ne_se_cache_pas_une_piste_quil_ne_partage_pas_seul ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_folded_instance_hides_every_layer_but_its_master ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_refused_drop_leaves_the_montage_untouched ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_selection_of_text_layers_saves_as_a_custom_gabarit ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_selection_that_is_not_a_motion_gabarit_is_refused ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_slug_keeps_letters_and_digits_and_never_starts_on_a_separator ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::all_five_motion_templates_drop_at_requested_time_alongside_long_sequence_track ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::dropping_a_gabarit_creates_linked_native_layers ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::dropping_a_quiz_template_in_landscape_uses_split_screen_and_extracts_bricks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::extracting_a_brick_poses_one_free_track_without_a_template_instance ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::mosaic_and_scoreboard_quiz_templates_drop_in_both_ratios_toggle_backdrop_and_extract_bricks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::moving_motion_template_group_updates_instance_start_for_subsequent_parameter_edits ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::removing_an_instance_withdraws_its_layers_and_their_tracks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::switching_aspect_ratio_automatically_relayouts_quiz_templates_and_undoes_cleanly ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::the_drop_preview_snaps_to_the_frame_grid_and_refuses_unusable_tracks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::the_scene_catalogue_unifies_motion_title_and_quiz ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::updating_motion_template_parameters_preserves_backdrop_visibility_and_unfolded_state ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::legacy_quiz_flag_migration_preserves_missing_and_unrecognized_flags_as_none ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::legacy_quiz_template_can_be_restored_as_one_clip_and_undone ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::quiz_drop_supports_portrait_and_landscape_but_rejects_other_ratios ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::quiz_scanner_stays_a_single_editable_clip_until_the_user_explodes_it ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::unpack_landscape_quiz_uses_split_screen_geometry ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::unpack_replaces_quiz_with_valid_linked_native_layers ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_baked_teaser_lands_on_its_own_track_at_the_playhead ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_hidden_teaser_track_is_refused_too ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_locked_teaser_track_is_refused_and_leaves_the_montage_untouched ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_rejected_teaser_deletes_the_file_it_had_copied_into_the_montage ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_second_teaser_reuses_the_track_and_a_replacement_keeps_the_position ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_stale_revision_rejects_the_teaser_without_touching_the_montage ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_teaser_beyond_the_document_horizon_is_rejected ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::an_abandoned_render_drops_the_copy_it_had_made ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::deleting_the_teaser_clip_forgets_the_recipe_that_made_it ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::deleting_the_teaser_track_forgets_every_recipe_it_carried ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::the_inserted_clip_carries_the_recipe_that_produced_it ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::the_insertion_never_moves_the_playhead_the_user_parked ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::two_teasers_cannot_overlap_on_the_teaser_track ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::undo_restores_the_document_and_keeps_the_source_rushes_selected ... ok
test editing_studio::workspace::composition_editor::tests::a_locked_track_never_receives_a_dropped_text_preset ... ok
test editing_studio::workspace::composition_editor::tests::a_preset_clip_and_its_treatment_undo_as_one_step ... ok
test editing_studio::workspace::composition_editor::tests::an_open_file_dialog_or_media_import_blocks_rendering ... ok
test editing_studio::workspace::composition_editor::tests::audio_trims_keep_at_least_one_frame_of_the_clip ... ok
test editing_studio::workspace::composition_editor::tests::broll_assembly_commits_once_and_undo_restores_the_original_composition ... ok
test editing_studio::workspace::composition_editor::tests::broll_assembly_is_rejected_while_a_media_import_is_pending ... ok
test editing_studio::workspace::composition_editor::tests::candidate_collision_search_uses_effective_anchored_audio_position ... ok
test editing_studio::workspace::composition_editor::tests::creating_a_track_from_a_timeline_drag_is_one_undoable_move ... ok
test editing_studio::workspace::composition_editor::tests::deleting_locked_non_sequence_clip_is_not_blocked_by_existing_text_overlap ... ok
test editing_studio::workspace::composition_editor::tests::design_frame_ripple_trim_persists_the_clip_duration_and_shifts_following_v1_frames ... ok
test editing_studio::workspace::composition_editor::tests::dragging_last_clip_off_track_keeps_empty_track_and_undo_restores_clip ... ok
test editing_studio::workspace::composition_editor::tests::dragging_text_clip_over_same_track_auto_stacks_on_drop_and_trim_clamps_to_neighbor ... ok
test editing_studio::workspace::composition_editor::tests::dropping_a_preset_on_a_free_text_track_reuses_that_track ... ok
test editing_studio::workspace::composition_editor::tests::dropping_a_preset_on_a_new_track_selects_the_inserted_clip ... ok
test editing_studio::workspace::composition_editor::tests::dropping_an_image_replaces_one_sequencer_slot_and_is_undoable ... ok
test editing_studio::workspace::composition_editor::tests::dropping_asset_on_new_track_preserves_other_empty_tracks_and_undo_restores_state ... ok
test editing_studio::workspace::composition_editor::tests::dropping_video_on_another_track_preserves_cross_track_overlap ... ok
test editing_studio::workspace::composition_editor::tests::empty_tracks_survive_activation_and_reload_for_explicit_management ... ok
test editing_studio::workspace::composition_editor::tests::every_text_preset_builds_a_validation_ready_clip ... ok
test editing_studio::workspace::composition_editor::tests::failed_composition_load_is_visible_and_does_not_mark_the_project_loaded ... ok
test editing_studio::workspace::composition_editor::tests::generated_candidate_moves_after_existing_voiceover_on_another_track ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_rejects_busy_editor_states ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_rejects_changed_project_or_composition ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_rejects_replaced_wav_before_commit ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_requires_one_unlocked_voice_track ... ok
test editing_studio::workspace::composition_editor::tests::imported_video_is_placed_after_an_overlapping_clip ... ok
test editing_studio::workspace::composition_editor::tests::invalidating_preview_manifest_refreshes_the_player_without_marking_dirty ... ok
test editing_studio::workspace::composition_editor::tests::known_unavailable_asset_cannot_be_dropped_into_timeline ... ok
test editing_studio::workspace::composition_editor::tests::locked_selected_track_does_not_block_imported_asset_placement ... ok
test editing_studio::workspace::composition_editor::tests::media_and_text_insertions_can_reuse_gaps_beside_a_narrative_sequence ... ok
test editing_studio::workspace::composition_editor::tests::media_operations_lock_undo_and_redo ... ok
test editing_studio::workspace::composition_editor::tests::media_path_status_tracks_same_path_metadata_changes_without_hashing ... ok
test editing_studio::workspace::composition_editor::tests::moving_a_linked_mixed_group_preserves_offsets_and_avoids_video_overlap ... ok
test editing_studio::workspace::composition_editor::tests::moving_linked_video_onto_an_overlapping_linked_video_is_rejected ... ok
test editing_studio::workspace::composition_editor::tests::moving_linked_video_to_a_full_track_keeps_the_group_unchanged ... ok
test editing_studio::workspace::composition_editor::tests::moving_video_clip_snaps_to_the_nearest_non_overlapping_slot ... ok
test editing_studio::workspace::composition_editor::tests::moving_video_clip_to_another_track_uses_that_tracks_free_slots ... ok
test editing_studio::workspace::composition_editor::tests::moving_video_to_a_full_track_keeps_its_original_track_and_position ... ok
test editing_studio::workspace::composition_editor::tests::multi_clip_selection_and_batch_deletion_in_single_undo_step ... ok
test editing_studio::workspace::composition_editor::tests::narrative_sequence_blocks_only_its_own_clip_ranges_and_track ... ok
test editing_studio::workspace::composition_editor::tests::poll_file_dialog_queues_multiple_selected_media_paths ... ok
test editing_studio::workspace::composition_editor::tests::proposal_preview_locks_edits_and_project_switching ... ok
test editing_studio::workspace::composition_editor::tests::quiz_clip_is_atomic_until_it_is_unpacked ... ok
test editing_studio::workspace::composition_editor::tests::rapid_inspector_edits_are_one_undo_step ... ok
test editing_studio::workspace::composition_editor::tests::read_only_compositions_refuse_text_presets ... ok
test editing_studio::workspace::composition_editor::tests::regeneration_shifts_an_anchored_candidate_when_the_new_take_would_overlap ... ok
test editing_studio::workspace::composition_editor::tests::rename_chronology_preserves_unsaved_active_edits ... ok
test editing_studio::workspace::composition_editor::tests::replacement_commit_is_rejected_if_source_is_available_again ... ok
test editing_studio::workspace::composition_editor::tests::replacement_source_identity_includes_path_hash_and_kind ... ok
test editing_studio::workspace::composition_editor::tests::selected_clip_on_locked_track_can_be_deleted_and_undone ... ok
test editing_studio::workspace::composition_editor::tests::selected_images_create_one_undoable_sequencer_in_selection_order ... ok
test editing_studio::workspace::composition_editor::tests::sequencer_timeline_drag_moves_trims_both_edges_and_undoes_atomically ... ok
test editing_studio::workspace::composition_editor::tests::snapping_moves_a_clip_edge_to_the_playhead_within_pixel_tolerance ... ok
test editing_studio::workspace::composition_editor::tests::stale_target_track_uses_source_track_collision_checks ... ok
test editing_studio::workspace::composition_editor::tests::text_audio_content_is_restored_by_composition_undo_and_redo ... ok
test editing_studio::workspace::composition_editor::tests::text_cannot_be_added_beyond_the_maximum_composition_duration ... ok
test editing_studio::workspace::composition_editor::tests::timeline_drag_rejection_tracks_narrative_sequence_collisions ... ok
test editing_studio::workspace::composition_editor::tests::timeline_drop_does_not_exceed_the_track_limit ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_clears_active_composition_removed_remotely ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_clears_its_error_after_success ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_does_not_overwrite_unsaved_local_edits ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_ignores_disconnected_stale_worker ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_preserves_existing_error_when_reporting_failure ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_preserves_selection_and_playhead ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_reports_disconnected_worker ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_reports_failure_without_replacing_composition ... ok
test editing_studio::workspace::composition_editor::tests::timeline_toolbar_capabilities_match_the_full_selection_and_edit_state ... ok
test editing_studio::workspace::composition_editor::tests::trim_gesture_cannot_create_a_track ... ok
test editing_studio::workspace::composition_editor::tests::trimming_audio_end_cannot_exceed_source_duration ... ok
test editing_studio::workspace::composition_editor::tests::trimming_audio_start_cannot_move_before_source_zero ... ok
test editing_studio::workspace::composition_editor::tests::tts_asset_insertion_failure_leaves_the_audio_asset_and_existing_clips_untouched ... ok
test editing_studio::workspace::composition_editor::tests::tts_asset_insertion_is_undoable_and_redoable ... ok
test editing_studio::workspace::composition_editor::tests::undo_and_redo_keep_the_latest_persisted_revision ... ok
test editing_studio::workspace::composition_editor::tests::undo_clears_a_clip_selection_removed_by_history ... ok
test editing_studio::workspace::composition_editor::tests::video_ab_assembly_is_one_undoable_and_redoable_composition_edit ... ok
test editing_studio::workspace::composition_editor::tests::video_trims_keep_at_least_one_frame_of_the_clip ... ok
test editing_studio::workspace::composition_editor::tests::video_variation_batch_is_one_undoable_edit_and_rejects_locked_tracks ... ok
test editing_studio::workspace::composition_editor::tests::voiceover_candidate_validation_is_undoable_and_clears_its_solo ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::capture_refuses_an_empty_track ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::capture_reports_detached_design_frames_and_assets ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::editor_copy_then_paste_is_one_undo_step ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_as_new_track_preserves_timecodes_and_detaches_frames ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_at_playhead_keeps_relative_offsets ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_into_another_composition_adds_missing_assets_once ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_refuses_locked_destination_and_track_limit ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::unique_track_name_adds_a_copy_suffix ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::active_render_from_another_project_is_still_reported ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::automatic_preview_defaults_to_first_180_seconds_only_above_ten_minutes ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::extreme_portrait_and_landscape_previews_reject_aspect_distortion ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::interrupted_finalizer_keeps_published_render_visible_and_reports_residual_files ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::preview_range_accepts_180_seconds_and_rejects_a_longer_range ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::published_render_survives_residual_cleanup_failure ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::queued_full_render_blocks_duplicates_and_can_be_cancelled_before_start ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::queued_render_snapshot_rejects_project_composition_and_revision_changes ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::rejected_start_does_not_replace_a_running_render_status ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_limits_accept_a_one_hour_1080p_60_fps_composition ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_limits_allow_hyperframes_and_keep_unqualified_pixi_motion_blocked ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_residual_cleanup_failure_preserves_primary_error ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_status_is_visible_only_for_its_project ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::renderer_ownership_requires_exact_active_preview_not_final_render ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::residual_path_scan_drops_missing_files_and_retains_present_files ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::short_preview_limits_use_range_duration_for_a_composition_over_one_hour ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::targeted_preview_passes_its_desktop_session_to_the_renderer ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::targeted_preview_passes_source_duration_to_the_renderer ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::targeted_preview_requires_the_same_clean_composition_and_edit_generation ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::worker_confirmation_removes_missing_residual_paths_from_running_status ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::audio_only_or_invalid_work_area_scope_cannot_create_a_blank_preview ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::scoped_preview_ignores_excluded_hyperframes_limits_but_full_render_keeps_them ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::work_area_preview_filters_unselected_tracks_without_mutating_the_source ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::work_area_preview_prunes_excluded_clip_metadata_and_only_clip_anchors ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::work_area_preview_scopes_and_recognizes_image_sequencers ... ok
test editing_studio::workspace::composition_silence::tests::silence_analysis_params_enforce_supported_bounds ... ok
test editing_studio::workspace::composition_silence::tests::voice_analysis_reads_only_the_requested_timeline_overlap ... ok
test editing_studio::workspace::composition_silence::tests::voice_pause_anchors_require_speech_to_resume_after_the_silence ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_accepts_hyperframes_without_silent_fallback ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_refuses_stale_revision_without_partial_write ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_rolls_back_composition_and_keeps_previews_if_status_write_fails ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_saves_variant_and_cleans_rejected_previews ... ok
test editing_studio::workspace::creative_proposals::tests::deferred_preview_cleanup_keeps_the_directory_when_report_is_missing_or_mismatched ... ok
test editing_studio::workspace::creative_proposals::tests::discard_proposal_set_removes_manifest_and_previews ... ok
test editing_studio::workspace::creative_proposals::tests::failed_active_pointer_delete_keeps_manifest_and_previews ... ok
test editing_studio::workspace::creative_proposals::tests::failed_active_pointer_update_keeps_the_previous_set_and_previews ... ok
test editing_studio::workspace::creative_proposals::tests::failed_preview_manifest_write_compensates_only_the_unrecorded_preview ... ok
test editing_studio::workspace::creative_proposals::tests::failed_previous_manifest_delete_rolls_back_registration_and_keeps_previews ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_after_replacement_is_compensated_without_resurrecting_old_set ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_result_cannot_reopen_an_applied_set ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_write_conflicts_with_apply_instead_of_reopening_its_snapshot ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_write_conflicts_with_replacement_without_resurrecting_old_set ... ok
test editing_studio::workspace::creative_proposals::tests::post_commit_cleanup_error_says_apply_was_already_committed ... ok
test editing_studio::workspace::creative_proposals::tests::proposal_preview_artifacts_are_confined_to_the_expected_run_directory ... ok
test editing_studio::workspace::creative_proposals::tests::register_and_load_active_set_round_trips ... ok
test editing_studio::workspace::creative_proposals::tests::registering_a_new_set_replaces_the_previous_one ... ok
test editing_studio::workspace::creative_proposals::tests::registration_refuses_a_composition_revision_changed_before_the_transaction ... ok
test editing_studio::workspace::creative_proposals::tests::registration_refuses_to_replace_a_set_after_its_active_pointer_snapshot_goes_stale ... ok
test editing_studio::workspace::creative_proposals::tests::replacing_applied_set_removes_its_retained_preview ... ok
test editing_studio::workspace::creative_proposals::tests::stale_discard_cannot_clear_a_replacement_set_pointer ... ok
test editing_studio::workspace::creative_proposals::tests::timed_out_preview_cleanup_waits_for_its_late_terminal_report ... ok
test editing_studio::workspace::design_composition_sync::tests::nearest_pause_inside_quarter_frame_window_is_snapped ... ok
test editing_studio::workspace::design_composition_sync::tests::new_scene_frame_starts_after_existing_manual_frame_clips ... ok
test editing_studio::workspace::design_composition_sync::tests::one_voice_clip_per_scene_uses_the_scene_voice_bounds ... ok
test editing_studio::workspace::design_composition_sync::tests::pauses_outside_tolerance_do_not_change_equal_distribution ... ok
test editing_studio::workspace::design_composition_sync::tests::scenes_are_not_assigned_guessed_voice_intervals_when_counts_differ ... ok
test editing_studio::workspace::design_composition_sync::tests::three_frames_are_distributed_over_one_voice_interval_without_gaps ... ok
test error_contract_tests::cli_error_adapter_preserves_versioned_codes_messages_and_retryability ... ok
test error_contract_tests::ui_v2_is_default_with_cli_and_bridge_preserved ... ok
test google_drive::api_v3::tests::api_v3_end_to_end_probe_push_and_pull_google_doc_as_markdown ... ok
test google_drive::api_v3::tests::api_v3_uses_resumable_upload_for_large_media_files ... ok
test google_drive::auto_sync::tests::auto_sync_cycle_pushes_new_files_then_reports_up_to_date ... ok
test google_drive::auto_sync::tests::fallback_switches_to_desktop_folder_when_api_v3_is_not_configured ... ok
test google_drive::editing_bridge::tests::exports_lightweight_editing_context_rhythm_audit_and_contact_sheet_idempotently ... ok
test google_drive::editing_bridge::tests::imports_gemini_proposal_non_destructively_into_new_chronology ... ok
test google_drive::engine::tests::default_bridge_syncs_docs_and_contact_sheet_without_pushing_raw_media ... ok
test google_drive::engine::tests::gdoc_shortcuts_and_unsafe_remote_extensions_are_reported_not_pulled ... ok
test google_drive::engine::tests::info_md_is_protected_against_remote_overwrite_even_with_keep_remote ... ok
test google_drive::engine::tests::pull_imports_gemini_edits_and_new_markdown_files ... ok
test google_drive::engine::tests::stale_plan_digest_blocks_apply ... ok
test google_drive::engine::tests::three_way_conflict_is_detected_and_copy_conflict_preserves_local ... ok
test google_drive::oauth::tests::authorize_url_uses_full_drive_scope_for_gemini_visibility ... ok
test google_drive::oauth::tests::callback_query_validates_state_and_handles_errors ... ok
test google_drive::oauth::tests::parses_desktop_installed_client_json_and_rejects_web_client ... ok
test google_drive::oauth::tests::pkce_pair_generates_distinct_verifier_and_s256_challenge ... ok
test google_drive::tests::api_v3_pkce_authorize_url_uses_drive_scope_and_s256 ... ok
test google_drive::tests::quick_sync_pushes_in_one_click_then_reports_up_to_date ... ok
test google_drive::tests::sanitize_drive_folder_name_preserves_folder_id_and_strips_windows_forbidden_chars ... ok
test google_drive::tests::sqlite_persists_google_drive_config_and_migrates_v1_to_5min_editing_bridge ... ok
test host_window::tests::host_rect_intersect_partial_and_disjoint ... ok
test host_window::tests::host_rect_min_max_and_edges ... ok
test host_window::tests::host_wakeup_noop_is_safe ... ok
test host_window::tests::host_wakeup_request_repaint_after_wakes_for_short_delays_only ... ok
test hyperframes_cli_resources::tests::references_are_complete_and_exports_preserve_user_files_and_reuse_verified_bytes ... ok
test hyperframes_studio::tests::active_hyperframes_error_is_state_not_sticky_event_feedback ... ok
test hyperframes_studio::tests::changing_project_clears_old_error_notice_but_keeps_queued_events ... ok
test hyperframes_studio::tests::hyperframes_errors_are_forwarded_once_to_the_shared_browser_panel ... ok
test hyperframes_studio::tests::notice_error_remains_pending_after_a_success_notice ... ok
test hyperframes_studio::tests::switching_project_discards_pending_startup_and_old_endpoint ... ok
test layout::tests::a_visible_but_empty_legacy_right_dock_does_not_open_during_migration ... ok
test layout::tests::hidden_legacy_right_dock_does_not_open_an_empty_panel ... ok
test layout::tests::hidden_panel_cannot_restore_an_expanded_layout ... ok
test layout::tests::new_preferences_start_with_one_hidden_bottom_panel ... ok
test layout::tests::panel_dimensions_are_bounded_and_reject_non_finite_values ... ok
test layout::tests::panel_view_usage_round_trips_and_invalid_usage_does_not_discard_layout ... ok
test layout::tests::shell_layout_preferences_round_trip_through_desktop_settings ... ok
test layout::tests::version_four_settings_round_trip_without_legacy_keys ... ok
test layout::tests::version_one_bottom_terminal_migration_keeps_its_height_and_visibility ... ok
test layout::tests::version_two_migration_keeps_terminal_position_visibility_and_size ... ok
test media::tests::closed_catalog_validation_recomputes_classification_and_rejects_broken_lineage ... ok
test media::tests::project_summary_json_uses_the_web_schema_and_is_recomputed_from_segments ... ok
test media::tests::reconciles_sources_without_losing_existing_classification ... ok
test media::tests::search_matches_case_insensitive_terms_across_provenance_fields ... ok
test media::tests::source_segments_and_derivatives_keep_lineage_and_origin ... ok
test media::tests::summary_stays_unclassified_until_media_segments_are_declared ... ok
test migration::tests::failed_blob_cleanup_is_reported_without_masking_import_error ... ok
test migration::tests::imports_browser_archive_files_and_keeps_d1_as_current_version ... ok
test migration::tests::imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts ... ignored, importe uniquement une sauvegarde du D1 local; définir TRACK_CONTENT_TEST_D1_SOURCE
test migration::tests::iso_timestamp_parser_rejects_impossible_calendar_dates ... ok
test migration::tests::preview_and_import_are_read_only_idempotent_and_preserve_exact_link ... ok
test migration::tests::refuses_import_if_source_changed_after_preview ... ok
test migration_tests::browser_import_backfills_indexed_schema_for_legacy_receipts_without_replaying_data ... ok
test migration_tests::browser_import_keeps_current_run_when_its_updated_at_is_ambiguous ... ok
test migration_tests::browser_import_keeps_divergent_browser_revision_beside_d1_current_revision ... ok
test migration_tests::browser_import_keeps_updated_run_as_current_and_preserves_prior_version ... ok
test migration_tests::browser_import_preserves_source_media_and_exact_links_and_is_idempotent ... ok
test migration_tests::browser_import_recognizes_identical_run_across_distinct_archives_as_replay ... ok
test migration_tests::browser_import_rollback_removes_only_blobs_created_by_the_failed_run ... ok
test migration_tests::d1_fingerprint_covers_history_rows_and_owner_columns ... ok
test migration_tests::d1_import_blocks_conflicting_existing_capcut_link_and_reports_it ... ok
test migration_tests::d1_import_blocks_every_project_when_the_source_reuses_a_draft_id ... ok
test migration_tests::d1_import_blocks_same_capcut_draft_when_its_title_differs ... ok
test migration_tests::d1_import_preserves_project_history_as_non_current_revisions_and_replays_idempotently ... ok
test migration_tests::d1_import_reports_when_new_title_would_invalidate_local_capcut_link ... ok
test motion::tests::dynamic_fields_and_defaults_match_web_templates ... ok
test motion::tests::embedded_catalog_keeps_all_web_sequences_and_controls ... ok
test motion::tests::imports_existing_web_configuration_and_preserves_project_settings ... ok
test motion::tests::motion_cli_request_is_versioned_and_closed_and_asset_paths_are_scoped ... ok
test motion::tests::motion_disk_receipt_must_preserve_the_approved_estimate ... ok
test motion::tests::motion_receipt_resources_must_match_the_registered_render_plan ... ok
test motion::tests::motion_snapshots_reject_unknown_projects_options_and_templates ... ok
test motion_templates::tests::automation_recipe_exports_full_template_automation_and_pipeline_metadata ... ok
test motion_templates::tests::embedded_catalog_has_all_123_source_templates_and_categories ... ok
test motion_templates::tests::fixed_cadence_checks_exact_slot_count_and_preflight_requires_sources ... ok
test motion_templates::tests::provided_image_storyboard_supports_add_remove_and_reordering_without_losing_media ... ok
test motion_templates::tests::template_switch_preserves_existing_media_captions_and_nondefault_title ... ok
test offscreen_renderer_contract::tests::renderer_run_id_uses_the_shared_ascii_grammar_and_160_character_limit ... ok
test offscreen_renderer_contract::tests::renderer_url_binds_the_expected_project_and_preserves_the_studio_snapshot ... ok
test offscreen_renderer_contract::tests::renderer_url_rejects_noncanonical_origins_and_ambiguous_claims ... ok
test project_media_paths::tests::default_root_is_sibling_of_canonical_project_directory ... ok
test project_media_paths::tests::folder_id_and_category_reject_path_injection ... ok
test project_media_paths::tests::generated_voice_resolves_a_basename_only_inside_its_hub_category ... ok
test project_media_paths::tests::media_root_overrides_are_outside_forbidden_project_directories ... ok
test project_media_paths::tests::override_requires_an_absolute_non_traversing_path ... ok
test project_media_paths::tests::project_id_lookup_reads_only_canonical_info_identity ... ok
test project_media_paths::tests::standard_tree_creation_rejects_symlink_components_when_supported ... ok
test project_registry_sync::tests::explicit_active_status_overrides_historical_archived_link_state ... ok
test project_root::test_env::project_root_env_guard_restores_previous_value_and_serializes ... ok
test quiz_video::tests::exposes_three_country_presets_and_three_templates ... ok
test script_bridge::process_path_tests::node_process_paths_preserve_drive_unc_and_unicode ... ok
test script_bridge::tests::installed_runtime_path_exposes_bundled_tools_and_ffmpeg ... ok
test script_bridge::tests::malformed_stdout_response_emits_bridge_error_with_line_context ... ok
test script_bridge::tests::release_runtime_requires_bundled_node_while_development_can_use_path ... ok
test script_bridge::tests::stderr_read_error_is_recorded_and_stops_the_reader ... ok
test script_bridge::tests::stderr_reader_bounds_long_lines_and_continues_draining ... ok
test script_bridge::tests::stderr_reader_does_not_mark_a_line_at_the_limit_as_truncated ... ok
test script_bridge::tests::stderr_reader_keeps_draining_after_non_utf8_diagnostic_bytes ... ok
test script_bridge::tests::stdout_read_error_emits_bridge_error_with_cause ... ok
test services::audacity::tests::audacity_stdout_json_parses_latest_valid_stdout_entry ... ok
test services::audacity::tests::audacity_stdout_json_rejects_oversized_run_files_payload ... ok
test services::audacity::tests::validate_audacity_project_path_requires_regular_aup3_file ... ok
test services::context_share::comparison::tests::comparison_bundle_writes_montage_and_example_pngs_and_prompt ... ok
test services::context_share::comparison::tests::comparison_payload_clamps_eof_to_the_last_decodable_example_frame ... ok
test services::context_share::tests::bundle_has_versioned_manifest_absolute_paths_and_copy_reference ... ok
test services::context_share::tests::invalid_storage_path_does_not_return_a_success_bundle ... ok
test services::context_share::tests::missing_project_and_empty_selection_are_rejected ... ok
test services::context_share::tests::review_instant_keeps_exact_version_and_frame_metadata ... ok
test services::context_share::tests::selected_clip_fallback_works_without_a_multi_target_snapshot ... ok
test services::context_share::tests::selection_freezes_dirty_revision_and_exact_video_source_overlap ... ok
test services::context_share::tests::stale_selection_snapshot_for_another_project_is_rejected ... ok
test services::context_share::tests::target_time_and_capture_date_are_machine_readable ... ok
test sites::bookmarks::tests::accepts_a_valid_intentionally_empty_browser_tree ... ok
test sites::bookmarks::tests::accepts_local_host_shortcuts_and_rejects_unsafe_schemes ... ok
test sites::bookmarks::tests::corrupt_bookmarks_file_is_rejected_without_a_partial_tree ... ok
test sites::bookmarks::tests::migration_command_queue_reports_full_and_disconnected_without_waiting ... ok
test sites::bookmarks::tests::migration_journal_rejects_unknown_states_and_invalid_progress ... ok
test sites::bookmarks::tests::migration_result_is_acknowledged_only_when_durable_progress_proves_it ... ok
test sites::bookmarks::tests::migration_verification_requires_the_ordered_imported_sequence ... ok
test sites::bookmarks::tests::reads_the_chromium_bookmarks_file_format_with_ordered_names ... ok
test sites::bookmarks::tests::rejects_missing_roots_and_malformed_nodes ... ok
test sites::browser_sessions::tests::catalogue_round_trips_and_future_version_is_preserved_on_refusal ... ok
test sites::browser_sessions::tests::creation_and_rename_keep_stable_ids_and_normalized_unique_names ... ok
test sites::browser_sessions::tests::stale_catalog_writer_cannot_overwrite_another_window_update ... ok
test sites::browser_tabs::tests::clear_refuses_future_and_unknown_session_snapshots_without_removing_bytes ... ok
test sites::browser_tabs::tests::invalid_unknown_session_and_future_version_are_refused_without_rewrite ... ok
test sites::browser_tabs::tests::schema_one_migrates_all_pages_to_default ... ok
test sites::browser_tabs::tests::snapshot_keeps_page_order_sessions_and_selected_index ... ok
test sites::browser_tabs::tests::snapshot_rejects_empty_oversized_and_invalid_selection ... ok
test sites::flow_browser::controller::downloads::tests::destination_is_frozen_before_transfer_completion_and_cancellation_is_durable ... ok
test sites::flow_browser::controller::downloads::tests::download_receipts_are_atomic_and_keep_the_previous_destination_until_replaced ... ok
test sites::flow_browser::controller::page_stream::tests::a_page_transfer_is_read_in_chunks_and_released_after_eof ... ok
test sites::flow_browser::controller::page_stream::tests::malformed_cdp_chunk_fails_the_reader_and_still_releases_its_remote_object ... ok
test sites::flow_browser::controller::page_stream::tests::page_chunks_reject_invalid_base64_inconsistent_sizes_and_oversized_blocks ... ok
test sites::flow_browser::controller::page_stream::tests::page_stream_import_is_project_scoped_durable_and_retry_preserves_the_batch_byte_total ... ignored, fixture locale isolée : TRACK_CONTENT_DESKTOP_DATA_DIR et LOCALAPPDATA doivent être sous work/
test sites::flow_browser::controller::target_binding_tests::closed_targets_and_authentication_pages_fail_closed ... ok
test sites::flow_browser::controller::target_binding_tests::duplicate_urls_do_not_allow_another_target_or_profile ... ok
test sites::flow_browser::controller::tests::choosing_a_destination_preserves_a_projectless_selection ... ok
test sites::flow_browser::controller::tests::deferred_import_never_moves_to_another_page_or_a_new_selection ... ok
test sites::flow_browser::controller::tests::deferred_import_snapshot_rejects_replaced_media_even_when_count_is_unchanged ... ok
test sites::flow_browser::controller::tests::import_busy_and_transport_errors_preserve_selected_media_for_retry ... ok
test sites::flow_browser::controller::tests::import_error_without_receipt_clears_the_false_recovery_action ... ok
test sites::flow_browser::controller::tests::manual_download_origin_tracks_only_the_active_main_frame_navigation ... ok
test sites::flow_browser::controller::tests::page_changes_do_not_unlock_an_import_before_its_result_arrives ... ok
test sites::flow_browser::controller::tests::picker_snapshot_keeps_temporary_source_scheme_and_retry_index ... ok
test sites::flow_browser::controller::tests::project_switch_clears_download_destination_before_worker_snapshot ... ok
test sites::flow_browser::controller::tests::projectless_download_requests_a_destination_and_keeps_selection ... ok
test sites::flow_browser::controller::tests::selection_phase_reports_busy_and_keeps_the_one_click_import_available ... ok
test sites::flow_browser::controller::tests::stale_import_progress_verification_and_errors_do_not_replace_current_state ... ok
test sites::flow_browser::controller::tests::stale_page_or_project_selection_events_do_not_replace_current_choices ... ok
test sites::flow_browser::embed::browser_job::tests::__browser_job_probe ... ok
test sites::flow_browser::embed::browser_job::tests::closing_job_terminates_root_and_same_executable_descendant ... ok
test sites::flow_browser::embed::protocol::offscreen_renderer_contract::tests::renderer_run_id_uses_the_shared_ascii_grammar_and_160_character_limit ... ok
test sites::flow_browser::embed::protocol::offscreen_renderer_contract::tests::renderer_url_binds_the_expected_project_and_preserves_the_studio_snapshot ... ok
test sites::flow_browser::embed::protocol::offscreen_renderer_contract::tests::renderer_url_rejects_noncanonical_origins_and_ambiguous_claims ... ok
test sites::flow_browser::embed::protocol::tests::bounds_carries_a_revision_and_presentation_ack_is_versioned ... ok
test sites::flow_browser::embed::protocol::tests::download_start_carries_its_page_and_start_time ... ok
test sites::flow_browser::embed::protocol::tests::legacy_config_does_not_enable_the_windowless_preview ... ok
test sites::flow_browser::embed::protocol::tests::occlusion_rect_is_clipped_to_the_viewport ... ok
test sites::flow_browser::embed::protocol::tests::renderer_authorization_command_and_ack_keep_all_correlation_ids ... ok
test sites::flow_browser::embed::protocol::tests::stale_presentation_events_and_bounds_are_rejected ... ok
test sites::flow_browser::embed::protocol::tests::startup_restore_accepts_only_a_valid_multi_page_selection ... ok
test sites::flow_browser::embed::tests::authenticated_hello_requires_matching_schema_token_and_pid ... ok
test sites::flow_browser::embed::tests::close_before_authenticated_hello_waits_for_handshake ... ok
test sites::flow_browser::embed::tests::each_browser_attempt_gets_a_distinct_preserved_log_directory ... ok
test sites::flow_browser::embed::tests::queued_download_events_survive_navigation_event_bursts ... ok
test sites::flow_browser::embed::tests::runtime_manifest_checks_versions_and_component_hashes ... ok
test sites::flow_browser::human_verification::tests::manual_handoff_during_shutdown_keeps_the_restore_plan ... ok
test sites::flow_browser::human_verification::tests::regular_content_and_browser_pages_do_not_trigger_a_restart ... ok
test sites::flow_browser::human_verification::tests::security_pages_hand_back_control_on_any_http_site ... ok
test sites::flow_browser::lifecycle::tests::a_new_tab_during_recovery_preserves_existing_pages_and_selected_profile ... ok
test sites::flow_browser::lifecycle::tests::an_inactive_workspace_cannot_expose_its_native_child ... ok
test sites::flow_browser::lifecycle::tests::an_overlay_keeps_the_pending_browser_start_current ... ok
test sites::flow_browser::lifecycle::tests::selecting_a_cached_tab_reopens_all_urls_in_their_original_profiles ... ok
test sites::flow_browser::local_surface::lifecycle_tests::cancelled_startup_finishes_without_consuming_the_exit_signal_twice ... ok
test sites::flow_browser::local_surface::lifecycle_tests::closing_an_unused_surface_does_not_wait_for_a_nonexistent_process ... ok
test sites::flow_browser::local_surface::lifecycle_tests::profile_lock_timeout_does_not_acquire_after_its_deadline ... ok
test sites::flow_browser::local_surface::lifecycle_tests::requested_close_does_not_turn_into_a_crash_or_restart_block ... ok
test sites::flow_browser::local_surface::lifecycle_tests::unexpected_exit_stays_failed_across_frame_polls_until_explicit_teardown ... ok
test sites::flow_browser::media_import::tests::declared_content_length_is_case_insensitive_and_ignored_for_encoded_bodies ... ok
test sites::flow_browser::media_import::tests::durable_receipt_is_atomically_replaced_when_an_operation_is_reverified ... ok
test sites::flow_browser::media_import::tests::flow_image_staging_publishes_hash_named_asset_in_hub ... ok
test sites::flow_browser::media_import::tests::isolated_synthetic_import_is_project_scoped_durable_and_idempotent ... ignored, fixture locale isolée : fournir TRACK_CONTENT_DESKTOP_DATA_DIR et LOCALAPPDATA sous work/
test sites::flow_browser::media_import::tests::page_stream_close_failure_after_staging_keeps_the_imported_artifact_successful ... ok
test sites::flow_browser::media_import::tests::page_stream_close_failures_keep_stage_errors_and_record_cleanup_warnings ... ok
test sites::flow_browser::media_import::tests::rejected_non_media_does_not_consume_batch_bytes_before_the_next_valid_media ... ok
test sites::flow_browser::media_import::tests::staging_rejects_a_body_shorter_than_its_reliable_http_length ... ok
test sites::flow_browser::media_import::tests::supported_images_must_decode_completely_before_they_are_verified ... ok
test sites::flow_browser::media_import::tests::verification_checks_presence_size_hash_and_project_reference ... ok
test sites::flow_browser::native_downloads::tests::delayed_download_events_keep_the_project_selected_when_cef_started_them ... ok
test sites::flow_browser::native_downloads::tests::destination_prompt_is_emitted_once_per_receipt ... ok
test sites::flow_browser::native_downloads::tests::download_event_backlog_is_not_dropped_at_the_old_queue_limit ... ok
test sites::flow_browser::native_downloads::tests::exhausted_import_retries_offer_manual_retry_using_kept_receipt ... ok
test sites::flow_browser::native_downloads::tests::explicit_same_id_choice_survives_generation_reset_after_restart ... ok
test sites::flow_browser::native_downloads::tests::failed_receipt_write_does_not_bind_project_in_memory ... ok
test sites::flow_browser::native_downloads::tests::failed_transfer_receipt_is_never_promoted_to_importable ... ok
test sites::flow_browser::native_downloads::tests::manual_filename_accepts_supported_media_downloads ... ok
test sites::flow_browser::native_downloads::tests::older_download_receipts_default_to_a_fresh_import_retry_budget ... ok
test sites::flow_browser::native_downloads::tests::pending_context_updates_coalesce_without_dropping_download_events ... ok
test sites::flow_browser::native_downloads::tests::project_active_at_download_start_remains_the_frozen_destination ... ok
test sites::flow_browser::native_downloads::tests::restored_project_without_explicit_choice_stays_unbound ... ok
test sites::flow_browser::native_downloads::tests::unresolved_download_tracks_the_latest_project_choice ... ok
test sites::flow_browser::page_recovery::tests::a_missing_cached_profile_refuses_recovery_without_replacing_it ... ok
test sites::flow_browser::page_recovery::tests::opening_in_a_profile_during_recovery_keeps_cached_and_queued_tabs ... ok
test sites::flow_browser::page_recovery::tests::switching_to_an_empty_profile_after_exit_keeps_other_profiles_tabs ... ok
test sites::flow_browser::presentation::tests::hidden_acknowledgement_of_a_visible_viewport_is_reasserted ... ok
test sites::flow_browser::presentation::tests::intentional_masks_and_hidden_or_minimized_parents_stay_hidden ... ok
test sites::flow_browser::presentation::tests::native_errors_are_not_cleared_by_retries ... ok
test sites::flow_browser::presentation::tests::preparing_indicator_has_a_five_second_deadline ... ok
test sites::flow_browser::presentation::tests::preparing_or_visible_acknowledgements_do_not_retry ... ok
test sites::flow_browser::presentation::tests::preparing_phase_polls_at_sparse_cadence_until_window_expires ... ok
test sites::flow_browser::presentation::tests::presentation_error_notification_is_one_shot_and_leaves_the_error_available ... ok
test sites::flow_browser::presentation::tests::requests_are_rate_limited ... ok
test sites::flow_browser::profile_recovery::tests::a_parent_that_returns_during_graceful_wait_prevents_termination ... ok
test sites::flow_browser::profile_recovery::tests::active_parent_or_cancellation_never_terminates ... ok
test sites::flow_browser::profile_recovery::tests::an_already_exited_helper_is_not_reported_as_terminated ... ok
test sites::flow_browser::profile_recovery::tests::cancellation_is_rechecked_before_the_termination_operation ... ok
test sites::flow_browser::profile_recovery::tests::graceful_close_recovers_orphan_without_termination ... ok
test sites::flow_browser::profile_recovery::tests::legacy_parent_pid_reuse_after_the_helper_birth_is_not_live ... ok
test sites::flow_browser::profile_recovery::tests::only_verified_orphan_after_graceful_timeout_is_terminated ... ok
test sites::flow_browser::profile_recovery::tests::parent_verification_error_never_reaches_termination ... ok
test sites::flow_browser::profile_recovery::tests::saved_parent_identity_is_checked_without_an_hwnd ... ok
test sites::flow_browser::session_record_schema_tests::legacy_schema_3_and_4_records_remain_readable_without_parent_identity ... ok
test sites::flow_browser::session_record_schema_tests::schema_5_requires_and_reads_the_parent_process_identity ... ok
test sites::flow_browser::session_worker::profile_lock_tests::cancels_profile_lock_wait_without_relaunching ... ok
test sites::flow_browser::session_worker::profile_lock_tests::lock_wait_timeout_is_bounded ... ok
test sites::flow_browser::session_worker::profile_lock_tests::waits_for_owner_to_release_the_profile_lock ... ok
test sites::flow_browser::tests::a_new_url_after_failed_startup_starts_a_new_single_page_plan ... ok
test sites::flow_browser::tests::active_browser_restore_restarts_after_reading_the_saved_tabs ... ok
test sites::flow_browser::tests::an_empty_browser_destination_opens_the_native_bookmark_manager ... ok
test sites::flow_browser::tests::blank_open_can_request_saved_tab_restoration ... ok
test sites::flow_browser::tests::chromium_startup_retry_is_limited_to_one_attempt ... ok
test sites::flow_browser::tests::disabling_restore_before_catalog_load_does_not_queue_snapshot_deletion ... ok
test sites::flow_browser::tests::explicit_navigation_during_background_restore_waits_without_restart ... ok
test sites::flow_browser::tests::explicit_url_does_not_override_or_consume_pending_snapshot_restore ... ok
test sites::flow_browser::tests::failed_snapshot_load_preserves_the_file_and_unblocks_requested_url ... ok
test sites::flow_browser::tests::flow_import_requires_a_verified_context_for_the_active_project ... ok
test sites::flow_browser::tests::flow_project_results_are_scoped_to_project_and_generation ... ok
test sites::flow_browser::tests::manual_browser_retry_is_only_offered_after_automatic_startup_retry_fails ... ok
test sites::flow_browser::tests::manual_retry_preserves_five_pending_tabs_and_the_active_index_after_startup_failure ... ok
test sites::flow_browser::tests::mode_change_during_snapshot_load_requeues_restore_for_new_generation ... ok
test sites::flow_browser::tests::mode_change_during_startup_preserves_restored_tabs_until_cef_reports_pages ... ok
test sites::flow_browser::tests::session_start_is_adopted_only_for_the_current_visible_request ... ok
test sites::flow_browser::tests::unrelated_browser_internal_pages_remain_blocked ... ok
test sites::flow_browser::windows::process_open_tests::access_denied_is_not_mistaken_for_a_dead_process_even_with_profile_lock ... ok
test sites::flow_browser::windows::process_open_tests::cancellation_stops_identity_retries_before_another_read ... ok
test sites::flow_browser::windows::process_open_tests::exhausted_access_denied_never_becomes_an_exited_process_result ... ok
test sites::flow_browser::windows::process_open_tests::only_access_denied_is_retryable ... ok
test sites::flow_browser::windows::process_open_tests::retries_access_denied_and_accepts_a_later_verified_identity ... ok
test sites::jobs_poll::tests::completed_worker_publishes_its_result ... ok
test sites::jobs_poll::tests::polling_a_blocked_worker_returns_without_waiting ... ok
test sites::tests::a_queued_site_job_can_be_claimed_only_once_across_connections ... ok
test sites::tests::browser_entry_starts_the_session_only_when_the_screen_is_entered ... ok
test sites::tests::changing_sites_project_invalidates_other_jobs_and_same_project_refresh_keeps_cache ... ok
test sites::tests::completed_pixabay_searches_are_reused_for_24_hours_by_exact_request_scope ... ok
test sites::tests::download_hosts_are_allowlisted_and_https_only ... ok
test sites::tests::failed_download_read_keeps_the_io_cause_and_removes_its_partial_file ... ok
test sites::tests::integrated_navigation_allows_web_domains_and_rejects_unsafe_schemes ... ok
test sites::tests::interrupted_partial_download_removes_the_staging_file ... ok
test sites::tests::interrupted_safe_jobs_requeue_but_cancelled_and_uncertain_jobs_do_not_resubmit ... ok
test sites::tests::media_preflight_accepts_active_canonical_registry_projects ... ok
test sites::tests::normalize_pixabay_and_pexels_extract_titles_tags_and_image_thumbnails ... ok
test sites::tests::pause_resume_cancel_and_project_isolation_are_enforced ... ok
test sites::tests::provider_media_names_and_categories_follow_the_hub_contract ... ok
test sites::tests::recovered_flow_poll_error_clears_only_its_own_visible_message ... ok
test sites::tests::recovery_reuses_a_hash_checked_final_file_and_removes_crash_partials ... ok
test sites::tests::request_id_is_idempotent_and_cannot_be_reused_with_other_parameters ... ok
test sites::tests::search_requests_are_versioned_bounded_and_closed_to_unknown_fields ... ok
test sites::tests::secondary_error_details_are_appended_without_replacing_the_primary_failure ... ok
test sites::tests::site_job_failure_codes_preserve_known_prefixes_and_fallback ... ok
test sites::tests::site_job_row_keeps_a_sql_null_as_missing_outputs ... ok
test sites::tests::site_job_row_parses_valid_outputs_json ... ok
test sites::tests::site_job_row_reports_corrupt_outputs_as_a_conversion_error ... ok
test sites::tests::sites_does_not_claim_another_job_until_failed_status_is_persisted ... ok
test sites::tests::sites_poll_results_are_scoped_to_project_and_generation ... ok
test sites::tests::stale_search_cache_without_normalizer_version_is_refreshed ... ok
test sites::tests::supervisor_failure_is_confirmed_only_for_the_same_durable_failure ... ok
test sites::tests::supervisor_zero_row_update_distinguishes_transition_missing_and_uncertain ... ok
test sites::tests::unverified_generation_requests_parse_but_remain_unavailable ... ok
test sites::tests::webview_runtime_probe_reports_status_without_offer_to_download ... ok
test speech::tests::analysis_import_preserves_the_selected_capcut_source_and_settings ... ok
test speech::tests::imports_analysis_envelope_and_preserves_reviewable_fields ... ok
test speech::tests::preflight_rejects_overlapping_ranges_and_bad_confidence ... ok
test speech::tests::report_never_claims_it_changed_capcut ... ok
test speech::tests::separation_plan_requires_visual_context_only_for_removed_segments ... ok
test speech::tests::source_hash_mismatch_blocks_review_export ... ok
test storage::browser_media::tests::browser_media_tables_are_added_when_reopening_schema_v7 ... ok
test storage::browser_media::tests::browser_reverify_updates_legacy_operations_without_revision_or_capcut_checks ... ok
test storage::browser_media::tests::registry_only_browser_import_is_idempotent_and_operation_updates_keep_artifacts ... ok
test storage::maintenance::tests::compact_dry_run_never_mutates_and_apply_preserves_current_revision ... ok
test storage::maintenance::tests::compact_respects_browser_storage_opt_in_and_retention_rules ... ok
test storage::maintenance::tests::compact_with_vacuum_creates_wal_backup_reclaims_disk_space_and_passes_integrity_check ... ok
test storage::maintenance::tests::runtime_pragmas_enable_wal_normal_sync_cache_and_incremental_auto_vacuum ... ok
test storage::maintenance::tests::storage_stats_reports_pages_freelist_and_table_payload_bytes ... ok
test storage::project_revisions::tests::active_project_with_missing_current_revision_is_distinct_from_absent_or_archived ... ok
test storage::project_revisions::tests::comparison_revision_and_operation_are_saved_atomically_for_the_matching_tool ... ok
test storage::tests::capcut_copy_link_and_human_decision_are_atomic_and_keep_one_to_one_titles ... ok
test storage::tests::copies_prototype_database_to_desktop_and_keeps_source ... ok
test storage::tests::design_frame_duration_migration_preserves_legacy_rows_as_unassigned ... ok
test storage::tests::invalid_desktop_database_does_not_silently_fall_back_to_prototype ... ok
test storage::tests::keeps_the_current_database_and_does_not_touch_legacy_sources ... ok
test storage::tests::lists_operations_and_artifacts_by_project_with_structured_json ... ok
test storage::tests::local_media_probe_cache_hits_only_the_same_size_and_modification_key ... ok
test storage::tests::local_media_probe_cache_migration_creates_table_and_preserves_existing_rows ... ok
test storage::tests::local_quiz_test_project_stays_blocked_and_unverified_in_the_cache ... ok
test storage::tests::migrates_local_app_data_prototype_to_an_injected_profile_root ... ok
test storage::tests::migration_keeps_primary_error_and_reports_failed_temporary_cleanup ... ok
test storage::tests::missing_temporary_file_counts_as_successful_cleanup ... ok
test storage::tests::native_project_creation_links_capcut_atomically_and_resumes_without_replacing_revision ... ok
test storage::tests::opening_database_rejects_a_future_schema_without_mutating_it ... ok
test storage::tests::prefers_the_existing_desktop_database_over_the_older_prototype ... ok
test storage::tests::project_bound_plans_migrate_without_guessing_legacy_project_ids ... ok
test storage::tests::project_media_edits_create_immutable_revisions_and_reject_stale_saves ... ok
test storage::tests::quiz_fixture_project_record_keeps_the_canonical_title ... ok
test storage::tests::recovery_fails_closed_for_a_running_run_without_worker_pid ... ok
test storage::tests::recovery_leaves_a_run_untouched_when_process_state_is_unknown ... ok
test storage::tests::registry_only_site_results_are_saved_in_the_durable_job_receipt ... ok
test storage::tests::revision_guard_rejects_stale_result_before_writing_any_rows ... ok
test storage::tests::saves_multiple_outputs_atomically_with_their_operation ... ok
test storage::tests::saves_operation_and_artifact_as_one_project_scoped_transaction ... ok
test storage::tests::saves_project_artifacts_idempotently_and_refuses_content_replacement ... ok
test storage::tests::studio_script_visual_agent_imports_migration_creates_table_and_index ... ok
test storage::tests::successful_migration_reports_when_temporary_cleanup_fails ... ok
test storage::tests::windows_process_open_errors_fail_closed_except_for_missing_pids ... ok
test storage::tests::windows_process_probe_distinguishes_running_and_missing_pids ... ok
test storage::tests::windows_process_wait_reports_active_finished_and_unknown_states ... ok
test system_command::tests::background_command_hides_console_for_a_console_child ... ok
test terminal::layout_tests::new_terminal_sessions_keep_the_default_shell ... ok
test terminal::managed_process_handle_tests::stop_reports_a_closed_channel ... ok
test terminal::managed_process_handle_tests::stop_sends_the_stop_message ... ok
test tool_catalog::tests::catalog_covers_current_native_tools_and_reference_pages ... ok
test tool_catalog::tests::module_action_shortcuts_only_reference_registered_script_ids ... ok
test tool_catalog::tests::native_commands_are_closed_and_scoped_to_catalogued_modules ... ok
test tool_catalog::tests::partial_module_status_matches_connected_desktop_adapters ... ok
test tool_catalog::tests::shared_search_covers_modules_settings_actions_and_engines ... ok
test tool_catalog::tests::shared_search_handles_empty_reference_pages ... ok
test tool_catalog::tests::unbound_or_destructive_capcut_writers_are_not_advertised_to_native_agents ... ok
test ui_bridge::drive::tests::apply_config_updates_maps_all_fields_and_clamps_interval ... ok
test ui_bridge::drive::tests::parse_probe_identity_extracts_email ... ok
test ui_bridge::embedded_ui::tests::embedded_index_html_is_non_empty_and_all_referenced_assets_exist ... ok
test ui_bridge::embedded_ui::tests::embedded_ui_rejects_traversal_and_handles_leading_slash ... ok
test ui_bridge::handlers::projects_handlers::tests::update_info_md_archived_status_replaces_only_status_line ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_defaults_to_bottom_studio_with_badges ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_falls_back_to_first_visible_drawer_when_active_is_hidden ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_rejects_invalid_values_and_keeps_one_visible_drawer ... ok
test ui_bridge::inspect::tests::inspect_has_zero_side_effects_on_script_bridge_and_visuals ... ok
test ui_bridge::inspect::tests::inspect_rejects_invalid_depth_and_unknown_domain ... ok
test ui_bridge::inspect::tests::inspect_summary_and_full_validate_against_desktop_inspect_v1_schema ... ok
test ui_bridge::inspect::tests::render_controller_cached_status_and_subrender_are_non_blocking ... ok
test ui_bridge::inspect::tests::settings_show_returns_structured_preferences ... ok
test ui_bridge::inspect::tests::silence_manager_latest_summary_returns_idle_without_jobs ... ok
test ui_bridge::inspect::tests::ui_state_sync_feeds_desktop_inspect_and_live_snapshot ... ok
test ui_bridge::parity_contract_tests::tests::handlers_has_no_trivial_ok_true_stubs ... ok
test ui_bridge::parity_contract_tests::tests::modularized_ui_bridge_and_ui_v2_submodules_remain_present ... ok
test ui_bridge::parity_contract_tests::tests::ui_v2_screens_and_studio_views_exist_in_catalog ... ok
test ui_bridge::production::tests::compute_blockers_enforces_project_brief_and_required_inputs ... ok
test ui_bridge::production::tests::decide_review_rejects_empty_note_on_refusal ... ok
test ui_bridge::production::tests::loads_all_nine_recipes_with_labels ... ok
test ui_bridge::scripts::tests::collects_and_deduplicates_artifact_paths ... ok
test ui_bridge::scripts::tests::resolves_scope_project_id_correctly ... ok
test ui_bridge::studio_audio::tests::ducking_edits_target_music_and_list_voice_clips ... ok
test ui_bridge::studio_audio::tests::ducking_is_inactive_without_voice_clip ... ok
test ui_bridge::studio_audio::tests::kind_parser_accepts_ui_aliases ... ok
test ui_bridge::studio_comparison::tests::rejects_missing_montage_png ... ok
test ui_bridge::studio_comparison::tests::serializes_reference_candidate_origin ... ok
test ui_bridge::studio_comparison::tests::validates_example_slot_bounds ... ok
test ui_bridge::studio_data::tests::resolve_insert_track_id_creates_new_track_even_when_existing_is_free ... ok
test ui_bridge::studio_data::tests::resolve_insert_track_id_respects_max_composition_tracks ... ok
test ui_bridge::studio_motion_ops::tests::add_graphic_with_vector_rig_validates_and_persists ... ok
test ui_bridge::studio_motion_ops::tests::align_clips_centers_text_and_resets_video_position_keyframe ... ok
test ui_bridge::studio_motion_ops::tests::apply_camera_25d_generates_parallax_keyframes_proportional_to_depth ... ok
test ui_bridge::studio_motion_ops::tests::apply_motion_scene_json_rejects_invalid_schema_or_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::apply_motion_scene_json_updates_existing_graphic_in_snake_case_and_creates_without_clip_id ... ok
test ui_bridge::studio_motion_ops::tests::bake_audio_reactive_generates_smoothed_clamped_keyframes_from_peak_profile ... ok
test ui_bridge::studio_motion_ops::tests::bake_audio_reactive_supports_scale_xy_and_rejects_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_moves_and_eases_multiple_keys_atomically ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_rejects_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_supports_transform_group_target ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_merges_two_vector_layers_atomically ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_projects_lines_and_paths_preserving_relative_positions ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_subtract_builds_compound_evenodd_path ... ok
test ui_bridge::studio_motion_ops::tests::delete_transform_group_removes_group_and_its_keyframes ... ok
test ui_bridge::studio_motion_ops::tests::export_and_apply_motion_scene_json_roundtrips_vectors_masks_groups_and_keyframes ... ok
test ui_bridge::studio_motion_ops::tests::import_svg_graphic_parses_viewbox_paths_and_primitives ... ok
test ui_bridge::studio_motion_ops::tests::import_svg_graphic_rejects_empty_or_invalid_svg ... ok
test ui_bridge::studio_motion_ops::tests::set_clip_mask_adds_updates_and_removes_mask ... ok
test ui_bridge::studio_motion_ops::tests::toggle_template_collapse_flips_is_collapsed_flag ... ok
test ui_bridge::studio_motion_ops::tests::update_graphic_updates_style_and_vector_rig_respecting_lock ... ok
test ui_bridge::studio_motion_ops::tests::upsert_transform_group_creates_reassigns_and_prunes_empty_previous_group ... ok
test ui_bridge::studio_silence::tests::latest_summary_for_project_reads_ready_job_camel_case_fields ... ok
test ui_bridge::studio_silence::tests::reports_ripple_conflicts_from_locked_tracks_and_narrative_sequences ... ok
test ui_bridge::studio_silence::tests::validates_and_applies_multiple_remove_ranges_as_one_timeline_edit ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_commits_and_rolls_back_on_error ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_dry_run_leaves_comp_untouched ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_rejects_duplicate_ref_and_missing_kind ... ok
test ui_bridge::studio_stage_ops::tests::apply_stage_patch_rejects_wrong_schema_version ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_accepts_full_light_payload ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_roundtrip_keeps_world_and_deletes ... ok
test ui_bridge::studio_stage_ops::tests::locked_track_rejects_stage_mutations ... ok
test ui_bridge::studio_stage_ops::tests::set_clip_meta_and_upsert_action_validate ... ok
test ui_bridge::studio_stage_ops::tests::world_apply_same_world_preserves_previous_overrides ... ok
test ui_bridge::studio_text_audio::tests::empty_operation_batch_is_rejected_before_touching_the_store ... ok
test ui_bridge::studio_text_audio::tests::invalid_operation_payload_names_the_rejected_field ... ok
test ui_bridge::studio_text_audio::tests::projection_serializes_segment_kinds ... ok
test ui_bridge::studio_text_audio::tests::render_engine_parser_accepts_known_ids_only ... ok
test ui_bridge::studio_text_audio::tests::state_exposes_catalog_engines_and_cost_profiles ... ok
test ui_bridge::studio_text_audio::tests::timeline_rows_only_keep_tracks_with_text_or_audio ... ok
test ui_bridge::studio_timeline_ops::tests::delete_left_side_splits_and_ripples_main_track ... ok
test ui_bridge::studio_timeline_ops::tests::delete_right_side_keeps_prefix ... ok
test ui_bridge::studio_timeline_ops::tests::duplicate_single_clip_appends_contiguous_copy ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_auto_stacks_when_target_track_overlaps ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_compacts_main_track_when_magnet_enabled ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_insert_track_at_index_zero_creates_top_track ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_moves_linked_group_atomically ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_overlapping_visual_track_stacks_above_instead_of_origin ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_text_dropped_on_audio_track_zero_auto_stacks_above_never_bounces_back ... ok
test ui_bridge::studio_timeline_ops::tests::parse_share_targets_parses_ranges_and_clips ... ok
test ui_bridge::studio_timeline_ops::tests::paste_track_duplicates_at_playhead_and_merges ... ok
test ui_bridge::studio_timeline_ops::tests::reset_transformations_succeeds_on_image_clip_and_clears_all_keyframes ... ok
test ui_bridge::studio_timeline_ops::tests::set_keyframes_batch_accepts_snake_case_and_replaces_existing_frame ... ok
test ui_bridge::studio_timeline_ops::tests::set_keyframes_batch_updates_multiple_properties_atomically ... ok
test ui_bridge::studio_video_review::tests::export_file_names_strip_reserved_characters ... ok
test ui_bridge::tests::desktop_inspect_rpc_returns_structured_host_state ... ok
test ui_bridge::tests::embedded_bridge_server_serves_health_and_rejects_unauthenticated_media ... ok
test ui_bridge::tests::embedded_ui_http_serves_index_and_referenced_javascript_with_cache_headers ... ok
test ui_bridge::tests::internal_notify_rejects_missing_token_and_broadcasts_valid_event ... ok
test ui_bridge::tests::media_range_parser_and_percent_decoder_handle_edge_cases ... ok
test ui_bridge::tests::open_media_file_rejects_paths_outside_allowed_roots ... ok
test ui_bridge::tests::rpc_dispatcher_handles_navigation_window_and_diagnostics ... ok
test ui_bridge::tests::sanitize_drop_filename_strips_traversal_and_unsafe_chars ... ok
test ui_bridge::tests::studio_assets_catalogs_and_presets_are_exposed_cleanly ... ok
test ui_bridge::tests::window_command_parses_known_actions_and_rejects_unknown ... ok
test ui_v2::agent_live::tests::agent_live_fast_tick_only_tracks_pending_work ... ok
test ui_v2::agent_live::tests::destination_and_studio_view_mapping_covers_all_canonical_aliases ... ok
test ui_v2::agent_live::tests::live_state_snapshot_satisfies_agent_control_contract ... ok
test ui_v2::agent_live::tests::navigate_and_message_commands_emit_push_events_and_complete ... ok
test ui_v2::agent_live::tests::shell_preferences_maps_to_settings_and_layout_rpcs ... ok
test ui_v2::agent_live_osr::tests::agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict ... ok
test ui_v2::agent_live_studio::tests::agent_live_ack_resolves_deferred_request ... ok
test ui_v2::agent_live_studio::tests::agent_live_browser_commands_use_exact_open_url_and_session_order ... ok
test ui_v2::agent_live_studio::tests::agent_live_shell_preferences_persists_compact_layout ... ok
test ui_v2::agent_live_studio::tests::agent_live_studio_render_and_silence_controls_enforce_revision_and_human_gates ... ok
test ui_v2::agent_live_studio::tests::agent_live_studio_skills_hard_delete_requires_confirm_true ... ok
test ui_v2::cef_compositor::tests::async_window_op_throttle_prevents_83hz_cross_process_flood ... ok
test ui_v2::cef_compositor::tests::clamp_cutout_clips_partial_overlap_and_rejects_empty ... ok
test ui_v2::cef_compositor::tests::foreign_zorder_is_always_async ... ok
test ui_v2::cef_compositor::tests::host_slot_target_hides_all_foreign_cef_siblings ... ok
test ui_v2::cef_compositor::tests::inactive_cef_sibling_above_webview_is_demoted_but_target_and_host_are_kept ... ok
test ui_v2::cef_compositor::tests::unauthorized_foreign_cef_siblings_are_hidden_strictly_by_surface_mode ... ok
test ui_v2::native_audio_host::tests::native_audio_host_updates_monitor_and_reports_honest_meter_when_idle ... ok
test ui_v2::tests::bridge_commands_trigger_host_wakeup_immediately ... ok
test ui_v2::tests::browser_viewport_mode_is_strictly_scoped_across_all_screens ... ok
test ui_v2::tests::host_repaint_interval_drops_to_idle_when_no_cef_or_audio_active ... ok
test ui_v2::tests::host_repaint_interval_stays_60hz_when_cef_or_audio_active ... ok
test ui_v2::window_drag::tests::compute_restored_drag_origin_keeps_cursor_proportional ... ok
test ui_v2::window_drag::tests::compute_titlebar_anchor_y_clamps_for_any_dpi ... ok
test ui_v2::window_drag::tests::pack_screen_lparam_preserves_negative_monitor_coordinates ... ok
test webview_host::tests::activating_an_unprepared_cef_surface_preserves_the_current_surface ... ok
test worker::tests::bounded_reader_preserves_eof_and_truncation_behavior ... ok
test worker::tests::bounded_reader_propagates_read_errors_after_partial_data ... ok
test worker::tests::ffprobe_cleanup_diagnostics_are_appended_to_the_primary_error ... ok
test worker::tests::inherited_lease_reports_io_path_and_cause_after_the_wait_window ... ok
test worker::tests::inherited_lease_reports_json_path_and_decode_cause_after_the_wait_window ... ok
test worker::tests::inherited_lease_waits_for_a_missing_record_then_accepts_the_expected_worker ... ok
test worker::tests::inherited_lease_without_the_expected_pid_remains_fail_closed ... ok
test worker::tests::locates_a_packaged_install_without_a_cargo_target_directory ... ok
test worker::tests::media_command_cancellation_kills_and_reaps_the_child ... ok
test worker::tests::media_command_output_cap_stops_a_noisy_child ... ok
test worker::tests::media_command_test_child ... ok
test worker::tests::media_command_timeout_kills_and_reaps_the_child ... ok
test worker::tests::media_inspection_reports_missing_and_non_file_inputs ... ok
test worker::tests::media_inspection_user_message_includes_category_and_cause ... ok
test worker::tests::parses_common_video_frame_rates_without_accepting_invalid_values ... ok
test worker::tests::release_worker_requires_bundled_node_while_development_can_use_path ... ok
test worker::tests::worker_uses_the_same_scheduler_root_as_node_in_a_user_install ... ok

test result: ok. 1367 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 197.89s

     Running unittests src\agent_update.rs (native\track-content-desktop\target\debug\deps\track_content_desktop_agent_update-1bb6a04cae2704ba.exe)

running 1370 tests
test agent_cli::agent_runs::agent_contract_tests::agent_task_submission_requires_the_exact_project_id_of_its_plan ... ok
test agent_cli::agent_runs::agent_contract_tests::plan_request_keeps_legacy_v1_readable_but_actions_require_exact_project_id ... ok
test agent_cli::capcut::tests::caption_conversion_requires_exact_titles_and_exact_draft_id ... ok
test agent_cli::capcut::tests::capture_preflight_request_is_versioned_and_rejects_file_paths_and_confirmation_fields ... ok
test agent_cli::capcut::tests::cut_preview_request_is_versioned_closed_and_typed ... ok
test agent_cli::capcut::tests::transition_plan_request_is_versioned_closed_and_bounded ... ok
test agent_cli::dossiers::contract_tests::dossier_list_response_preserves_the_v1_project_fields ... ok
test agent_cli::dossiers::contract_tests::dossier_show_response_preserves_documents_prompts_and_revisions ... ok
test agent_cli::dynamic_text::tests::requests_have_a_closed_versioned_schema ... ok
test agent_cli::editing_studio::code_artefacts::tests::classify_records_and_reloads_the_creative_role ... ok
test agent_cli::editing_studio::code_artefacts::tests::purge_deletes_only_the_confirmed_fingerprint_and_journals_its_role ... ok
test agent_cli::editing_studio::code_artefacts::tests::purge_rechecks_the_expected_fingerprint_before_deleting ... ok
test agent_cli::editing_studio::code_artefacts::tests::purge_requires_confirmation_and_fails_closed_on_unverified_state ... ok
test agent_cli::editing_studio::code_artefacts::tests::requests_are_strict_and_paths_are_project_relative ... ok
test agent_cli::editing_studio::code_artefacts::tests::scan_exposes_artifacts_without_mutating_the_project ... ok
test agent_cli::editing_studio::creative_proposals::tests::preview_report_must_match_the_requested_run_identity ... ok
test agent_cli::editing_studio::creative_proposals::tests::running_preview_receipt_is_not_fabricated_as_failed_at_soft_timeout ... ok
test agent_cli::editing_studio::creative_proposals::tests::terminal_receipts_are_distinguished_from_indeterminate_effects ... ok
test agent_cli::editing_studio::motion_studio::c3_tests::cli_motion_scene_export_and_apply_roundtrip ... ok
test agent_cli::editing_studio::motion_studio::c3_tests::parse_track_depths_handles_snake_camel_non_finite_and_absent ... ok
test agent_cli::editing_studio::motion_studio::tests::preview_composition_auto_resolves_gsap_runtime_and_default_frames ... ok
test agent_cli::editing_studio::quiz::tests::add_quiz_clamps_duration_and_creates_dedicated_track ... ok
test agent_cli::editing_studio::quiz::tests::add_quiz_supports_landscape_and_rejects_unsupported_ratios_and_templates ... ok
test agent_cli::editing_studio::quiz::tests::quiz_update_and_unpack_work_without_a_window ... ok
test agent_cli::editing_studio::recap::tests::plan_reports_sources_shots_and_derived_composition_without_mutating_source ... ok
test agent_cli::editing_studio::recap::tests::selected_clip_ids_must_be_unique_existing_visible_image_or_video_clips ... ok
test agent_cli::editing_studio::script_visual_bounded_json_tests::bounded_reader_accepts_exact_limit ... ok
test agent_cli::editing_studio::script_visual_bounded_json_tests::bounded_reader_rejects_growth_past_configured_limit ... ok
test agent_cli::editing_studio::script_visuals::tests::agent_import_forces_provenance_and_unverified_rights ... ok
test agent_cli::editing_studio::script_visuals::tests::agent_import_rejects_idea_and_empty_reference_candidates ... ok
test agent_cli::editing_studio::script_visuals::tests::agent_video_metadata_is_replaced_with_inspected_source_metadata ... ok
test agent_cli::editing_studio::script_visuals::tests::auto_approval_rejects_noncontiguous_passage_coverage ... ok
test agent_cli::editing_studio::script_visuals::tests::bounded_media_hash_rejects_a_file_over_the_limit ... ok
test agent_cli::editing_studio::script_visuals::tests::exact_timed_passage_bounds_clear_timing_review_independently_of_approval ... ok
test agent_cli::editing_studio::script_visuals::tests::import_request_supports_composition_id_and_new_chronology ... ok
test agent_cli::editing_studio::script_visuals::tests::imported_agent_placements_are_proposed_and_timing_needs_review ... ok
test agent_cli::editing_studio::script_visuals::tests::local_media_must_remain_inside_the_media_hub_and_match_its_hash ... ok
test agent_cli::editing_studio::script_visuals::tests::passages_must_match_canonical_script_character_offsets ... ok
test agent_cli::editing_studio::script_visuals::tests::provenance_fields_alone_do_not_declare_transfer_rights ... ok
test agent_cli::editing_studio::script_visuals::tests::request_rejects_agent_supplied_provenance ... ok
test agent_cli::editing_studio::script_visuals::tests::request_uuid_is_canonicalized_before_idempotency_lookup ... ok
test agent_cli::editing_studio::script_visuals::tests::script_visuals_show_exposes_passages_candidates_placements_and_transfer_state ... ok
test agent_cli::editing_studio::script_visuals::tests::transfer_all_dry_run_then_confirm_inserts_three_verified_images_at_requested_times ... ok
test agent_cli::editing_studio::script_visuals::tests::transfer_all_options_require_track_and_default_to_dry_run ... ok
test agent_cli::editing_studio::script_visuals::tests::word_timing_is_preserved_and_kept_under_review ... ok
test agent_cli::editing_studio::skills::tests::section_keys_round_trip_through_the_shared_parser ... ok
test agent_cli::editing_studio::skills::tests::skill_edit_actions_reject_unknown_values ... ok
test agent_cli::editing_studio::stage_director::tests::stage_cli_roundtrip_and_stale_revision_check ... ok
test agent_cli::editing_studio::template::save_custom_tests::save_custom_enforces_revision_guards_collisions_and_builds_manifest ... ok
test agent_cli::editing_studio::template::save_custom_tests::the_request_is_strict_about_unknown_fields_and_required_bounds ... ok
test agent_cli::editing_studio::template::save_custom_tests::the_request_rejects_empty_duplicate_and_invalid_selections ... ok
test agent_cli::editing_studio::template::show_tests::apply_rejects_mismatched_expected_skill_sha256_and_passes_when_exact ... ok
test agent_cli::editing_studio::template::show_tests::hide_backdrop_track_supports_playbook_t_fond ... ok
test agent_cli::editing_studio::template::show_tests::show_payload_exposes_parameters_components_bounds_and_preview_recipe ... ok
test agent_cli::editing_studio::template::show_tests::show_rejects_unknown_template_ids ... ok
test agent_cli::editing_studio::template::show_tests::show_skill_verification_reports_mismatch_and_keeps_actual_digest ... ok
test agent_cli::editing_studio::text_audio::tests::check_estimates_text_overflow_and_simultaneous_visual_overlap ... ok
test agent_cli::editing_studio::text_audio::tests::script_pages_use_unicode_scalar_offsets_without_splitting_utf8 ... ok
test agent_cli::editing_studio::text_audio::tests::the_catalogue_documents_every_text_audio_action ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_delete_refuses_the_last_composition ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_duplicate_forks_identity_and_detaches_design_frames ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_rename_trims_and_bounds_the_name ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_reorder_requires_an_exact_permutation ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::chronology_requests_reject_unknown_fields ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::edit_request_accepts_both_operation_lists_in_order_and_rejects_unknown_fields ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::sequence_request_decodes_operations_and_rejects_unknown_fields ... ok
test agent_cli::editing_studio::timeline::request_contract_tests::timeline_preview_request_contract_validates_tiers_and_bounds ... ok
test agent_cli::editing_studio::timeline_assets::tests::asset_and_transfer_requests_decode_strictly ... ok
test agent_cli::editing_studio::timeline_assets::tests::asset_path_components_reject_traversal_and_invalid_ids ... ok
test agent_cli::editing_studio::timeline_assets::tests::expected_sha256_is_format_checked_and_compared_case_insensitively ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_lock_is_exclusive_and_persists_after_drop ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_rollback_preserves_media_overwritten_with_another_hash ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_rollback_preserves_preexisting_media_and_waveform ... ok
test agent_cli::editing_studio::timeline_assets::tests::import_rollback_removes_only_files_created_by_the_import ... ok
test agent_cli::editing_studio::timeline_assets::tests::move_preparation_detaches_templates_before_removing_their_clips ... ok
test agent_cli::editing_studio::timeline_assets::tests::move_preparation_prunes_cross_track_linked_groups ... ok
test agent_cli::editing_studio::timeline_assets::tests::move_preparation_removes_clips_and_preserves_the_original ... ok
test agent_cli::editing_studio::timeline_assets::tests::replacement_requires_both_referenced_and_destination_media_to_be_missing ... ok
test agent_cli::editing_studio::timeline_assets::tests::revision_guard_rejects_stale_compositions ... ok
test agent_cli::editing_studio::timeline_assets::tests::track_payload_copies_assets_and_clips_into_a_new_track ... ok
test agent_cli::editing_studio::timeline_assets::tests::track_payload_rejects_same_asset_id_with_different_content ... ok
test agent_cli::editing_studio::timeline_assets::tests::transfer_destination_requires_an_explicit_exclusive_target ... ok
test agent_cli::editing_studio::timeline_catalog_tests::catalog_lists_every_timeline_and_sequence_action ... ok
test agent_cli::media_catalog::tests::request_is_versioned_and_rejects_unknown_top_level_fields ... ok
test agent_cli::projects::c3_tests::cli_projects_archive_and_settings_update_persist_cleanly ... ok
test agent_cli::projects::contract_tests::agent_context_lists_at_most_25_projects_and_reports_total_counts ... ok
test agent_cli::projects::contract_tests::project_discovery_matches_the_agent_context_schema ... ok
test agent_cli::projects::contract_tests::project_list_page_rejects_non_numeric_arguments ... ok
test agent_cli::projects::contract_tests::selected_context_marks_cached_identity_unverified_without_claiming_sync ... ok
test agent_cli::results::contract_tests::artifact_page_response_uses_null_offset_for_the_last_page ... ok
test agent_cli::results::contract_tests::artifact_text_pages_validate_offsets_and_bound_limits ... ok
test agent_cli::results::contract_tests::history_page_limits_are_bounded ... ok
test agent_cli::results::contract_tests::operation_page_response_keeps_the_v1_shape_and_project_scope ... ok
test agent_cli::results::contract_tests::paged_result_commands_reject_empty_project_ids ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_1_chronology_and_transport_contracts ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_2_studio_controls ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_3_studio_controls ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_lot_5_shell_panel_and_dossier_contracts ... ok
test agent_cli::schemas::tests::desktop_command_schema_enforces_specialized_studio_contracts ... ok
test agent_cli::schemas::tests::every_schema_file_on_disk_is_indexed ... ok
test agent_cli::schemas::tests::lot_3_cli_schemas_validate_edit_transfer_and_captures_requests ... ok
test agent_cli::schemas::tests::lot_4_schemas_cover_skills_capcut_browser_and_gemini ... ok
test agent_cli::schemas::tests::schema_ids_and_files_resolve ... ok
test agent_cli::shortcuts::c3_tests::no_egui_wording_in_shortcuts_or_tool_catalog ... ok
test agent_cli::shortcuts::tests::every_shortcut_declares_either_a_command_or_an_explicit_exclusion ... ok
test agent_cli::shortcuts::tests::shortcuts_catalog_entries_are_well_formed_and_unique_per_context ... ok
test agent_cli::speech_review::tests::requests_are_versioned_and_reject_unknown_fields ... ok
test agent_registry::tests::action_history_persists_and_prunes_cleanly ... ok
test agent_registry::tests::agent_full_coverage_contract ... ok
test agent_registry::tests::agent_registry_integrity_and_zero_egui_leak ... ok
test agent_registry::tests::cli_catalog_has_no_invented_roots_and_covers_core_families ... ok
test agent_registry::tests::generated_outputs_validate_against_new_v1_schemas ... ok
test agent_registry::tests::headless_context_reads_running_flag_and_session_state ... ok
test agent_registry::tests::registry_aggregates_real_studio_skills_across_four_sections ... ok
test agent_registry::tests::registry_covers_all_tool_catalog_scripts ... ok
test agent_registry::tests::registry_cross_references_resolve ... ok
test agent_registry::tests::registry_evaluates_all_nine_preconditions_truthfully ... ok
test agent_registry::tests::registry_ids_are_unique_and_non_empty ... ok
test agent_registry::tests::registry_live_actions_match_contract_capabilities ... ok
test agent_registry::tests::registry_schema_refs_exist_in_embedded_schemas ... ok
test agent_registry::tests::rpc_search_and_suggest_populate_bridge_runtime_context ... ok
test agent_registry::tests::search_filters_by_domain_category_surface_risk_and_executable_now ... ok
test agent_registry::tests::search_handles_french_accents_aliases_and_ranking ... ok
test agent_registry::tests::suggest_never_returns_empty_on_active_project_with_composition_and_no_history ... ok
test agent_registry::tests::suggest_triggers_anti_loop_guard_after_two_consecutive_failures ... ok
test agent_registry::tests::suggest_uses_runtime_context_and_workflow_transitions ... ok
test agent_runtime::actor::tests::a_full_command_channel_refuses_without_blocking_the_caller ... ok
test agent_runtime::actor::tests::a_full_command_queue_retries_shutdown_without_blocking_the_caller ... ok
test agent_runtime::actor::tests::deferred_blocking_request_does_not_unblock_for_an_earlier_completion ... ok
test agent_runtime::actor::tests::deferred_blocking_request_resumes_only_after_its_completion ... ok
test agent_runtime::actor::tests::each_poll_handles_at_most_eight_requests_in_fifo_order ... ok
test agent_runtime::actor::tests::event_pages_advance_monotonically_and_continue_on_the_next_poll ... ok
test agent_runtime::actor::tests::failed_completion_retries_without_recording_the_message_event_twice ... ok
test agent_runtime::actor::tests::heartbeat_continues_without_another_poll ... ok
test agent_runtime::actor::tests::opening_the_session_does_not_block_the_caller ... ok
test agent_runtime::actor::tests::refused_session_open_is_reported_from_the_worker ... ok
test agent_runtime::actor::tests::shutdown_reports_a_successful_session_close_after_persisting_it ... ok
test agent_runtime::actor::tests::shutdown_reports_sqlite_failure_and_rolls_back_the_partial_close ... ok
test agent_runtime::contract::tests::lot4_gemini_requires_explicit_authorization_and_bounded_text ... ok
test agent_runtime::contract::tests::lot4_regenerate_candidate_and_project_review_are_strict ... ok
test agent_runtime::contract::tests::lot4_skills_capcut_and_browser_operations_are_strict ... ok
test agent_runtime::contract::tests::panel_navigation_accepts_dossier_and_rejects_removed_or_unknown_views ... ok
test agent_runtime::contract::tests::shell_preferences_accept_one_bounded_setting_at_a_time ... ok
test agent_runtime::contract::tests::studio_audio_tts_enforces_purpose_text_limits_and_enum_values ... ok
test agent_runtime::contract::tests::studio_audio_tts_requires_explicit_fields_and_rejects_forbidden_voices ... ok
test agent_runtime::contract::tests::studio_broll_agent_command_rejects_invalid_source_and_range ... ok
test agent_runtime::contract::tests::studio_broll_agent_command_roundtrips_and_accepts_long_timeout ... ok
test agent_runtime::contract::tests::studio_review_control_is_strict_and_bounded ... ok
test agent_runtime::contract::tests::work_panel_control_is_strict_and_bounded ... ok
test agent_runtime::tests::application_close_waits_for_the_actor_and_requires_a_choice_after_failure ... ok
test agent_runtime::tests::cancellation_is_atomic_and_completion_retries_do_not_duplicate_events ... ok
test agent_runtime::tests::command_idempotency_reservation_and_completion_do_not_replay_actions ... ok
test agent_runtime::tests::commands_for_a_previous_window_never_move_to_its_replacement ... ok
test agent_runtime::tests::deferred_studio_preview_allows_cold_start_deadline_only_for_preview_commands ... ok
test agent_runtime::tests::desktop_live_capabilities_advertise_the_lot2_studio_controls ... ok
test agent_runtime::tests::desktop_live_capabilities_advertise_the_lot3_studio_controls ... ok
test agent_runtime::tests::desktop_live_capabilities_schema_lists_studio_panels_and_lot_5_controls ... ok
test agent_runtime::tests::dialogue_survives_session_close_with_original_author_and_project ... ok
test agent_runtime::tests::event_cursor_is_lossless_across_pages_and_other_window_events ... ok
test agent_runtime::tests::invalid_requests_and_unknown_fields_are_refused_before_enqueue ... ok
test agent_runtime::tests::lot1_chronology_and_transport_validation_rejects_unsafe_values ... ok
test agent_runtime::tests::lot2_audio_analysis_commands_reject_out_of_range_values_and_unknown_fields ... ok
test agent_runtime::tests::lot2_render_silence_and_speech_commands_round_trip_and_validate ... ok
test agent_runtime::tests::lot4_capabilities_advertise_skills_capcut_and_browser_and_match_the_schema_enum ... ok
test agent_runtime::tests::lot4_gemini_regeneration_and_browser_values_are_rejected ... ok
test agent_runtime::tests::lot4_gemini_skills_capcut_and_browser_commands_round_trip_and_validate ... ok
test agent_runtime::tests::mailbox_rejects_absent_closed_and_expired_windows ... ok
test agent_runtime::tests::request_schema_and_serde_agree_on_all_command_variants ... ok
test agent_runtime::tests::studio_panels_rejects_design_and_frame_duplicate_visibility_override ... ok
test agent_runtime::tests::studio_preview_command_allows_an_omitted_range_for_native_auto_selection ... ok
test agent_runtime::tests::studio_preview_command_validates_range_and_target_frames ... ok
test agent_runtime::tests::studio_reveal_accepts_montage_video_view ... ok
test agent_runtime::tests::studio_reveal_accepts_text_audio_workbench_view ... ok
test agent_runtime::tests::studio_reveal_and_panel_commands_cover_every_real_view ... ok
test agent_runtime::tests::timeline_view_command_rejects_invalid_numeric_ranges ... ok
test agent_runtime::tests::unconfirmed_sessions_mark_pending_effects_without_changing_receipt_status ... ok
test artifact_access::tests::cancellation_removes_partial_export_and_preserves_existing_files ... ok
test artifact_access::tests::export_preserves_collisions_and_removes_only_its_own_invalid_copy ... ok
test dossiers::tests::concurrent_artifact_destination_hash_error_keeps_rename_and_hash_context ... ok
test dossiers::tests::concurrent_artifact_destination_with_different_hash_keeps_rename_error ... ok
test dossiers::tests::concurrent_artifact_destination_with_expected_hash_is_idempotent ... ok
test dossiers::tests::dossier_import_cancellation_cleans_pending_copy_and_can_resume_idempotently ... ok
test dossiers::tests::dossier_write_lock_serializes_mutations_and_releases_on_error ... ok
test dossiers::tests::export_copy_inside_project_root_uses_the_shared_write_lock ... ok
test dossiers::tests::export_never_overwrites_a_file ... ok
test dossiers::tests::failed_artifact_copy_keeps_primary_and_reports_pending_file_residue ... ok
test dossiers::tests::failed_dossier_cleanup_keeps_primary_and_reports_residual_path ... ok
test dossiers::tests::imports_are_previewed_read_only_idempotent_and_keep_divergent_dossier_versions ... ok
test dossiers::tests::imports_legacy_work_artifacts_and_executions_and_keeps_unlinked_records_archived ... ok
test dossiers::tests::imports_real_project_production_to_a_temporary_desktop_copy_when_configured ... ok
test dossiers::tests::index_backup_cleanup_failure_keeps_published_index_and_returns_warning ... ok
test dossiers::tests::legacy_payload_reader_preserves_io_cause_and_keeps_bad_json_archivable ... ok
test dossiers::tests::lists_and_reads_allowlisted_documents_and_prompt_files ... ok
test dossiers::tests::project_dossier_creation_rejects_stale_registry_duplicate_links_and_title_mismatch ... ok
test dossiers::tests::project_dossier_creation_uses_max_index_and_folder_id_and_updates_native_index ... ok
test dossiers::tests::published_index_cleanup_warning_keeps_created_dossier ... ok
test dossiers::tests::rollback_preserves_primary_and_reports_restore_and_temp_cleanup_failures ... ok
test dossiers::tests::rollback_treats_missing_temporary_file_as_cleaned ... ok
test dossiers::tests::save_users_notes_refuses_to_race_a_dossier_import ... ok
test dossiers::tests::saves_users_notes_with_compare_and_swap_and_preserves_conflicting_text ... ok
test dynamic_text_cli_support::tests::exposes_the_six_web_templates_and_creates_bounded_cues ... ok
test dynamic_text_cli_support::tests::generated_exports_and_preflight_are_deterministic_for_a_draft ... ok
test dynamic_text_cli_support::tests::native_render_request_preserves_the_complete_template_and_project_scope ... ok
test dynamic_text_cli_support::tests::saves_srt_and_manifest_as_hashed_project_artifacts ... ok
test dynamic_text_cli_support::tests::template_switch_updates_default_title_and_theme ... ok
test dynamic_text_cli_support::tests::validates_and_registers_a_rendered_mp4_atomically ... ok
test editing_studio::audio_results::tests::audio_receipt_storage_is_optional_for_legacy_receipts ... ok
test editing_studio::audio_skills::audio_skills_tests::audio_skills_catalog_loads_all_skills ... ok
test editing_studio::broll_assembler::tests::discarded_preparation_removes_its_uncommitted_copy ... ok
test editing_studio::broll_assembler::tests::existing_destination_accepts_only_the_expected_regular_file ... ok
test editing_studio::broll_assembler::tests::fill_selection_uses_only_the_selected_in_out_interval ... ok
test editing_studio::broll_assembler::tests::partial_under_supply_stops_after_each_source_was_used_once ... ok
test editing_studio::broll_assembler::tests::planner_rejects_video_overlap_on_the_target_track ... ok
test editing_studio::broll_assembler::tests::source_discovery_advertises_only_inspectable_video_containers ... ok
test editing_studio::broll_assembler::tests::ten_long_sources_are_sampled_fairly_and_voice_cuts_follow_pause_ends ... ok
test editing_studio::broll_assembler::tests::three_short_sources_loop_without_consecutive_repeats_and_keep_margins ... ok
test editing_studio::code_artifacts_purge::tests::active_timeline_blocks_direct_delete_and_leaves_the_file_intact ... ok
test editing_studio::code_artifacts_purge::tests::directory_purge_refuses_nested_source_recipes ... ok
test editing_studio::code_artifacts_purge::tests::generated_media_and_code_sources_are_not_purgeable ... ok
test editing_studio::code_artifacts_purge::tests::live_purge_guard_rejects_dirty_saving_and_render_states ... ok
test editing_studio::code_artifacts_purge::tests::purge_rechecks_expected_fingerprint_after_journaling ... ok
test editing_studio::code_artifacts_purge::tests::purge_rechecks_live_state_before_deleting ... ok
test editing_studio::code_artifacts_purge::tests::successful_purge_records_intent_and_completion ... ok
test editing_studio::code_artifacts_purge::tests::verified_staging_directory_without_source_recipes_can_be_purged ... ok
test editing_studio::code_artifacts_scanner::tests::connect_code_outputs_links_same_production_subdir_without_generic_false_positives ... ok
test editing_studio::code_artifacts_scanner::tests::production_documents_with_draft_in_their_name_stay_protected ... ok
test editing_studio::code_artifacts_scanner::tests::project_generated_media_is_not_a_purge_candidate ... ok
test editing_studio::code_artifacts_scanner::tests::raw_media_sources_are_visible_but_never_purgeable ... ok
test editing_studio::code_artifacts_scanner::tests::scan_lists_fabrication_code_and_only_project_scoped_work ... ok
test editing_studio::code_artifacts_scanner::tests::strip_verbatim_prefix_normalizes_windows_extended_paths ... ok
test editing_studio::code_artifacts_scanner::tests::system_housekeeping_files_are_ignored_during_scan ... ok
test editing_studio::code_artifacts_scanner::tests::timeline_reconciliation_matches_assets_across_chronologies ... ok
test editing_studio::code_artifacts_scanner::tests::timeline_reconciliation_resolves_relative_asset_paths_and_directory_hashes ... ok
test editing_studio::code_artifacts_scanner::tests::work_scan_uses_project_slug_without_matching_generic_title_words ... ok
test editing_studio::code_motion::tests::accepts_local_deterministic_css_and_comments_and_svg_local_urls ... ok
test editing_studio::code_motion::tests::accepts_only_pinned_motion_gsap_and_three_runtimes ... ok
test editing_studio::code_motion::tests::normalizes_omitted_runtime_metadata_to_canonical_bundle ... ok
test editing_studio::code_motion::tests::rejects_mismatched_runtime_and_oversized_source ... ok
test editing_studio::code_motion::tests::rejects_network_and_implicit_clock ... ok
test editing_studio::composition::composition_asset_metadata_tests::inspected_image_metadata_reads_dimensions_from_the_file_probe ... ok
test editing_studio::composition::composition_asset_metadata_tests::inspected_video_metadata_keeps_rational_fps_and_portrait_dimensions ... ok
test editing_studio::composition::composition_asset_metadata_tests::inspected_video_metadata_rejects_a_codec_the_editor_cannot_transfer ... ok
test editing_studio::composition::tests::a_generic_track_accepts_video_image_text_and_audio_clips ... ok
test editing_studio::composition::tests::ae_compositing_effects_blends_masks_and_transform_groups_validate_and_round_trip ... ok
test editing_studio::composition::tests::aspect_ratio_rejects_empty_dimensions_and_produces_even_exact_canvases ... ok
test editing_studio::composition::tests::canvas_size_downscales_dci_4k_with_even_dimensions ... ok
test editing_studio::composition::tests::canvas_size_upscales_small_sources_to_renderable_dimensions ... ok
test editing_studio::composition::tests::clip_box_style_rejects_an_invalid_code_motion_spec ... ok
test editing_studio::composition::tests::composition_duration_includes_time_anchored_motion_endpoints ... ok
test editing_studio::composition::tests::composition_frame_rate_caps_unsupported_source_rates ... ok
test editing_studio::composition::tests::first_visual_media_only_adopts_the_default_unconfigured_canvas ... ok
test editing_studio::composition::tests::linked_groups_merge_mixed_clip_types_and_unlink_members ... ok
test editing_studio::composition::tests::narrative_sequences_reject_duplicate_ids_members_and_missing_clips ... ok
test editing_studio::composition::tests::older_composition_json_defaults_to_no_linked_groups_or_inferred_sequences ... ok
test editing_studio::composition::tests::pixijs_and_hyperframes_share_kinetic_headline_visual_tokens ... ok
test editing_studio::composition::tests::pixijs_and_hyperframes_share_supported_procedural_motion_patterns ... ok
test editing_studio::composition::tests::quiz_clips_support_exact_portrait_and_landscape_dimensions ... ok
test editing_studio::composition::tests::render_engine_round_trips_and_accepts_hyperframes ... ok
test editing_studio::composition::tests::schema7_composition_migrates_to_current_with_pixi_default_engine ... ok
test editing_studio::composition::tests::schema8_composition_migration_persists_an_existing_standard_ratio ... ok
test editing_studio::composition::tests::schema8_custom_canvas_remains_custom_and_is_not_replaced_by_first_media ... ok
test editing_studio::composition::tests::source_audio_mute_ids_default_for_legacy_compositions_and_round_trip ... ok
test editing_studio::composition::tests::stage_worlds_and_lights_parity_between_pixi_and_hyperframes ... ok
test editing_studio::composition_bake::tests::lock_heartbeat_preserves_owner_and_drop_removes_only_its_lock ... ok
test editing_studio::composition_bake::tests::malformed_or_oversized_receipts_are_invalid_cache_entries ... ok
test editing_studio::composition_bake::tests::queued_runner_messages_are_handed_over_once ... ok
test editing_studio::composition_store::tests::composition_save_links_and_unlinks_design_frames_with_duration_mirrors ... ok
test editing_studio::composition_store::tests::delete_composition_checked_enforces_revision_and_last_composition_inside_tx ... ok
test editing_studio::creative_system::tests::cost_profile_rejects_depth_text_above_its_layer_budget ... ok
test editing_studio::creative_system::tests::creative_direction_rejects_unknown_pack ... ok
test editing_studio::creative_system::tests::embedded_catalog_parses_and_passes_validation ... ok
test editing_studio::creative_system::tests::engine_capabilities_cover_all_element_kinds_in_v1 ... ok
test editing_studio::creative_system::tests::every_pack_and_demo_resolves_to_a_declared_direction ... ok
test editing_studio::creative_system::tests::legacy_creative_direction_defaults_to_balanced_profile ... ok
test editing_studio::creative_system::tests::motion_anchor_against_composition_resolves_known_references ... ok
test editing_studio::creative_system::tests::motion_anchor_rejects_minimum_signed_offset_without_overflow ... ok
test editing_studio::creative_system::tests::motion_budget_rejects_aggregate_key_node_and_element_overages ... ok
test editing_studio::creative_system::tests::motion_element_validation_rejects_bad_style_and_keys ... ok
test editing_studio::creative_system::tests::motion_time_anchor_cannot_exceed_composition_duration ... ok
test editing_studio::design::tests::correction_round_trip_requires_exact_board_approval_and_keeps_old_revisions ... ok
test editing_studio::image_sequencer::tests::asset_and_track_removal_helpers_preserve_sequencer_references ... ok
test editing_studio::image_sequencer::tests::composition_mutations_validate_transactionally ... ok
test editing_studio::image_sequencer::tests::decomposition_requires_at_least_one_assigned_image ... ok
test editing_studio::image_sequencer::tests::deleting_a_referenced_track_or_asset_is_rejected_before_commit ... ok
test editing_studio::image_sequencer::tests::equal_duration_preserves_manual_slots_and_distributes_the_remainder ... ok
test editing_studio::image_sequencer::tests::fixed_cadence_uses_cadence_and_stretches_the_last_automatic_slot ... ok
test editing_studio::image_sequencer::tests::invalid_manual_budget_leaves_timing_unchanged ... ok
test editing_studio::image_sequencer::tests::pruning_empty_template_tracks_keeps_a_sequencer_track ... ok
test editing_studio::image_sequencer::tests::render_support_rejects_layouts_and_styles_without_a_renderer ... ok
test editing_studio::image_sequencer::tests::schema_12_migrates_and_missing_field_defaults_empty ... ok
test editing_studio::image_sequencer::tests::schema_12_migration_preserves_a_populated_sequencer_collection ... ok
test editing_studio::image_sequencer::tests::schema_13_migration_normalizes_legacy_unrendered_sequencer_styles ... ok
test editing_studio::image_sequencer::tests::sequencer_instances_participate_in_shared_clip_queries ... ok
test editing_studio::image_sequencer::tests::voice_and_marker_cues_snap_automatic_boundaries_in_timeline_order ... ok
test editing_studio::image_sequencer::tests::voice_sync_without_cues_falls_back_to_equal_distribution ... ok
test editing_studio::media::tests::file_hash_stops_before_open_when_cancelled ... ok
test editing_studio::media::tests::frame_enumeration_stops_when_cancelled_before_parsing ... ok
test editing_studio::media::tests::header_probe_checks_cancellation_before_touching_the_path ... ok
test editing_studio::media::tests::header_probe_reads_duration_and_dimensions_without_a_frame_index ... ok
test editing_studio::media::tests::nearest_frame_uses_decoded_timestamps_and_prefers_earlier_ties ... ok
test editing_studio::motion_template_builder::tests::a_valid_selection_becomes_a_motion_manifest ... ok
test editing_studio::motion_template_builder::tests::graphic_layers_and_keyframes_are_preserved_with_graphic_backdrop ... ok
test editing_studio::motion_template_builder::tests::invalid_ids_empty_selections_and_media_layers_are_refused ... ok
test editing_studio::motion_template_builder::tests::too_many_tracks_and_too_long_selections_are_refused ... ok
test editing_studio::native_playback::audio::tests::a_bus_fader_scales_only_its_own_family ... ok
test editing_studio::native_playback::audio::tests::audio_plan_budget_counts_shared_chunks_once_and_rejects_overflow ... ok
test editing_studio::native_playback::audio::tests::audio_window_keeps_a_short_preroll_and_prefetches_before_the_end ... ok
test editing_studio::native_playback::audio::tests::duck_ramp_is_a_cosine_and_not_a_straight_line ... ok
test editing_studio::native_playback::audio::tests::duck_ramp_is_continuous_at_the_attack_and_release_boundaries ... ok
test editing_studio::native_playback::audio::tests::mix_frame_splits_the_buses_and_leaves_undeclared_music_at_full_level ... ok
test editing_studio::native_playback::audio::tests::mixer_applies_clip_gain_envelope_and_fades_without_interrupting_time ... ok
test editing_studio::native_playback::audio::tests::music_ducks_during_voiceover_and_restores_after_release ... ok
test editing_studio::native_playback::audio::tests::offset_clip_envelope_points_use_global_timeline_time ... ok
test editing_studio::native_playback::audio::tests::sample_plan_switches_segments_at_the_source_chunk_boundary ... ok
test editing_studio::native_playback::audio::tests::segment_cache_evicts_the_least_recently_used_key_at_its_budget ... ok
test editing_studio::native_playback::audio::tests::the_master_fader_scales_the_sum_and_leaves_bus_levels_pre_master ... ok
test editing_studio::native_playback::clock::tests::clock_is_stationary_until_first_device_output_buffer ... ok
test editing_studio::native_playback::clock::tests::pause_and_seek_rebase_the_audio_clock ... ok
test editing_studio::native_playback::engine::image_preview_tests::native_playback_does_not_abort_when_sequencer_has_unrendered_styles ... ok
test editing_studio::native_playback::engine::tests::native_quiz_preview_evaluates_opacity_position_and_scale_keyframes ... ok
test editing_studio::native_playback::engine::tests::native_video_preview_applies_crop_and_slow_zoom ... ok
test editing_studio::native_playback::engine::tests::quiz_blur_uses_the_nearest_visible_active_video_below_its_track ... ok
test editing_studio::native_playback::engine::tests::review_audio_signature_changes_when_media_hash_changes ... ok
test editing_studio::native_playback::engine::tests::seeking_outside_an_inflight_audio_window_cancels_that_worker ... ok
test editing_studio::native_playback::metering::tests::a_full_scale_stereo_tone_reads_its_energy_plus_the_k_offset ... ok
test editing_studio::native_playback::metering::tests::bus_levels_see_only_their_own_contribution ... ok
test editing_studio::native_playback::metering::tests::gating_pulls_the_integrated_toward_the_tone_not_the_silence ... ok
test editing_studio::native_playback::metering::tests::halving_the_amplitude_drops_loudness_by_six_decibels ... ok
test editing_studio::native_playback::metering::tests::k_weighting_cuts_sub_bass_and_boosts_brilliance ... ok
test editing_studio::native_playback::metering::tests::long_playback_bounds_the_history_and_declares_a_loudness_range ... ok
test editing_studio::native_playback::metering::tests::meter_refuses_an_unqualified_sample_rate ... ok
test editing_studio::native_playback::metering::tests::phase_correlation_separates_in_phase_and_inverted_stereo ... ok
test editing_studio::native_playback::metering::tests::reset_clears_every_accumulator ... ok
test editing_studio::native_playback::metering::tests::silence_reads_the_floor_instead_of_a_plausible_number ... ok
test editing_studio::native_playback::metering::tests::the_analysis_helper_measures_a_rendered_buffer_like_a_stream ... ok
test editing_studio::native_playback::metering::tests::the_shared_bridge_maps_infinite_loudness_onto_the_floor ... ok
test editing_studio::native_playback::metering::tests::the_shared_bridge_round_trips_a_snapshot ... ok
test editing_studio::native_playback::metering::tests::the_short_term_window_slides_instead_of_averaging_forever ... ok
test editing_studio::native_playback::metering::tests::true_peak_finds_the_inter_sample_peak_of_a_quarter_rate_sine ... ok
test editing_studio::native_playback::metering::tests::true_peak_measures_the_louder_channel_not_the_stereo_sum ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_ignores_native_presentation_changes ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_only_composition_starts_a_motion_cache_entry ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_range_covers_the_clip_and_ignores_an_unrelated_tail ... ok
test editing_studio::native_playback::motion_cache::tests::code_motion_source_changes_the_motion_cache_manifest ... ok
test editing_studio::native_playback::motion_cache::tests::hidden_disabled_or_non_solo_code_motion_does_not_start_a_cache ... ok
test editing_studio::native_playback::motion_cache::tests::motion_cache_range_covers_motion_and_ignores_unrelated_composition_tail ... ok
test editing_studio::native_playback::motion_cache::tests::motion_cache_range_is_snapped_to_whole_frames ... ok
test editing_studio::native_playback::motion_cache::tests::native_overlay_content_does_not_change_the_motion_cache_manifest ... ok
test editing_studio::native_playback::motion_cache::tests::quiz_only_composition_does_not_start_a_motion_cache ... ok
test editing_studio::native_playback::video::tests::alpha_webm_uses_the_software_video_decoder ... ok
test editing_studio::native_playback::video::tests::bounded_ring_drops_oldest_frames_and_keeps_newest ... ok
test editing_studio::native_playback::video::tests::rejects_zero_or_excessive_video_dimensions_before_allocating ... ok
test editing_studio::native_playback::video::tests::subtle_preview_look_is_part_of_the_decoder_filter_chain_only_when_enabled ... ok
test editing_studio::peak_profile::tests::a_bucket_always_holds_several_samples ... ok
test editing_studio::peak_profile::tests::a_cache_file_written_by_another_version_is_refused ... ok
test editing_studio::peak_profile::tests::a_pcm_file_larger_than_the_media_can_hold_is_refused ... ok
test editing_studio::peak_profile::tests::a_profile_survives_its_cache_file ... ok
test editing_studio::peak_profile::tests::a_tail_shorter_than_one_bucket_is_still_reported ... ok
test editing_studio::peak_profile::tests::a_truncated_cache_file_is_refused ... ok
test editing_studio::peak_profile::tests::buckets_stay_fine_for_short_media_and_bounded_for_long_media ... ok
test editing_studio::peak_profile::tests::each_bucket_keeps_the_loudest_sample_of_its_window ... ok
test editing_studio::peak_profile::tests::range_queries_cover_the_clip_and_clamp_to_the_profile ... ok
test editing_studio::peak_profile::tests::streaming_a_file_in_chunks_gives_the_same_profile_as_one_pass ... ok
test editing_studio::peak_profile::tests::the_cache_sits_next_to_the_imported_asset ... ok
test editing_studio::peak_profile::tests::the_pcm_budget_decides_the_read_rate ... ok
test editing_studio::peak_profile::tests::the_pcm_file_is_folded_while_it_is_read ... ok
test editing_studio::script_visuals::tests::legacy_candidate_defaults_new_metadata_fields ... ok
test editing_studio::script_visuals::tests::legacy_passage_defaults_visual_beat_spec_fields ... ok
test editing_studio::script_visuals::tests::legacy_placement_defaults_review_state_to_approved ... ok
test editing_studio::script_visuals::tests::legacy_word_cue_deserializes_without_timing ... ok
test editing_studio::script_visuals::tests::test_sync_script_visual_document_with_composition_and_preserve_decisions ... ok
test editing_studio::script_visuals::tests::validate_rejects_out_of_range_display_duration ... ok
test editing_studio::script_visuals::tests::validate_rejects_word_cue_outside_passage_timing ... ok
test editing_studio::script_visuals::tests::validate_rejects_word_cue_with_incomplete_timing ... ok
test editing_studio::script_visuals::tests::validate_rejects_word_cues_that_run_backwards_in_time ... ok
test editing_studio::script_visuals_check::script_visuals_check_tests::passes_diverse_animated_multi_medium_act ... ok
test editing_studio::script_visuals_check::script_visuals_check_tests::rejects_chevaline_wallpaper_6_assets_over_long_duration_and_static_images ... ok
test editing_studio::script_visuals_check::script_visuals_check_tests::rejects_transferred_static_image_clip_without_keyframes_or_motion ... ok
test editing_studio::script_visuals_edit::tests::confirm_passage_timing_clears_the_flag ... ok
test editing_studio::script_visuals_edit::tests::copy_visual_research_to_document_transfers_candidates_passages_and_placements ... ok
test editing_studio::script_visuals_edit::tests::create_placement_rejects_a_duplicate_candidate ... ok
test editing_studio::script_visuals_edit::tests::every_catalogued_operation_deserializes ... ok
test editing_studio::script_visuals_edit::tests::invalid_bounds_leave_the_document_untouched ... ok
test editing_studio::script_visuals_edit::tests::passage_timing_propagates_only_to_matching_placements ... ok
test editing_studio::script_visuals_edit::tests::refresh_voice_reference_requires_voiceover_and_flags_timing_changes ... ok
test editing_studio::script_visuals_edit::tests::replace_candidate_relagates_old_and_shortens_on_short_video ... ok
test editing_studio::script_visuals_edit::tests::review_state_transitions_are_direct ... ok
test editing_studio::script_visuals_edit::tests::set_visual_spec_and_split_passage_into_beats_preserve_script_and_timing ... ok
test editing_studio::script_visuals_store::agent_import_tests::agent_import_receipt_is_atomic_and_replayable ... ok
test editing_studio::script_visuals_store::agent_import_tests::operation_pages_keep_recovery_rows_separate_from_the_full_archive ... ok
test editing_studio::script_visuals_store::agent_import_tests::receipt_history_pages_use_timestamp_and_id_without_skipping_rows ... ok
test editing_studio::script_visuals_store::agent_import_tests::script_visual_document_identity_does_not_decode_payload_json ... ok
test editing_studio::script_visuals_store::agent_import_tests::script_visual_document_load_rejects_oversize_json_before_deserialization ... ok
test editing_studio::script_visuals_store::agent_import_tests::script_visual_documents_are_isolated_per_chronology ... ok
test editing_studio::script_visuals_transfer::frame_snap_tests::half_frame_rounding_is_deterministic_and_has_no_cumulative_drift ... ok
test editing_studio::script_visuals_transfer::frame_snap_tests::rejects_negative_time_and_invalid_frame_rates ... ok
test editing_studio::script_visuals_transfer::frame_snap_tests::snaps_to_exact_integer_and_rational_frame_rates ... ok
test editing_studio::script_visuals_transfer::placement_review_tests::only_approved_visual_placements_can_transfer ... ok
test editing_studio::skill_catalog::tests::audio_merge_hides_legacy_text_skill_copies ... ok
test editing_studio::skill_catalog::tests::built_in_skill_ids_are_owned_by_one_window ... ok
test editing_studio::skill_catalog::tests::catalog_customizations_round_trip_through_json_settings ... ok
test editing_studio::skill_catalog::tests::custom_skill_is_added_and_persistently_removed_from_catalog_state ... ok
test editing_studio::skill_catalog::tests::edited_builtin_is_overridden_and_permanently_hidden ... ok
test editing_studio::skill_catalog::tests::foreign_skill_ids_stay_out_of_every_non_owner_catalog ... ok
test editing_studio::skills_edit::tests::create_update_soft_delete_restore_and_hard_delete_run_on_every_section ... ok
test editing_studio::skills_edit::tests::every_section_exposes_a_non_empty_base_catalog ... ok
test editing_studio::skills_edit::tests::generated_ids_are_unique_and_slugged ... ok
test editing_studio::skills_edit::tests::skill_input_requires_every_mandatory_field ... ok
test editing_studio::skills_edit::tests::update_and_deletes_reject_an_unknown_or_foreign_skill_id ... ok
test editing_studio::stage_director::tests::action_continuity_before_entrance_and_after_zoom_push ... ok
test editing_studio::stage_director::tests::action_delta_evaluates_rise_in_and_zoom_push ... ok
test editing_studio::stage_director::tests::behind_characters_resolves_below_min_character_z ... ok
test editing_studio::stage_director::tests::camera_interpolation_uses_unified_easing ... ok
test editing_studio::stage_director::tests::dof_blur_respects_all_sharp_and_aperture ... ok
test editing_studio::stage_director::tests::unified_easing_endpoints_and_monotonic_smooth ... ok
test editing_studio::stage_director::tests::validate_rejects_duplicate_action_id ... ok
test editing_studio::stage_puppet::tests::compute_rig_from_alpha_grid_detects_silhouette_bounds ... ok
test editing_studio::stage_puppet::tests::evaluate_puppet_action_delta_computes_head_tilt_and_lean_in ... ok
test editing_studio::stage_puppet::tests::stage_puppet_parity_between_pixi_and_hyperframes ... ok
test editing_studio::stage_puppet::tests::validate_character_rig_accepts_default_and_rejects_out_of_bounds ... ok
test editing_studio::stage_worlds::tests::catalog_has_8_canonical_worlds ... ok
test editing_studio::stage_worlds::tests::evaluate_stage_light_at_interpolates_and_clamps ... ok
test editing_studio::stage_worlds::tests::validate_rejects_unknown_world_and_too_many_lights ... ok
test editing_studio::store::tests::active_project_resolves_from_canonical_files_when_worktree_cache_is_empty ... ok
test editing_studio::store::tests::complete_composition_list_uses_stable_creation_order_and_persists_primary_order ... ok
test editing_studio::store::tests::composition_load_rejects_oversize_json_before_deserialization ... ok
test editing_studio::store::tests::composition_pages_use_a_stable_keyset_and_preserve_all_rows ... ok
test editing_studio::store::tests::composition_text_audio_survives_save_reload_and_rejects_stale_revision ... ok
test editing_studio::store::tests::review_batch_requires_an_exact_new_frame_and_only_user_resolves ... ok
test editing_studio::template_catalog_db::tests::fts5_falls_back_to_or_query_when_strict_and_returns_empty ... ok
test editing_studio::template_catalog_db::tests::fts5_indexes_and_searches_thousands_style_templates_with_pagination ... ok
test editing_studio::template_catalog_db::tests::linked_skill_digest_covers_markdown_and_canonical_rules ... ok
test editing_studio::template_catalog_db::tests::migration_from_schema_v1_rebuilds_cleanly_to_v2 ... ok
test editing_studio::template_catalog_db::tests::sync_detects_version_bump_and_skill_edit_for_same_template_id ... ok
test editing_studio::template_macro::tests::apply_template_component_poses_one_brick_without_its_backdrop ... ok
test editing_studio::template_macro::tests::apply_template_component_rejects_unknown_bricks_and_locked_targets ... ok
test editing_studio::template_macro::tests::consecutive_template_insertions_fill_more_than_32_tracks ... ok
test editing_studio::template_macro::tests::downgrade_instance_from_v2_to_v1_is_rejected ... ok
test editing_studio::template_macro::tests::fable_css_wave_card_uses_native_graphics_and_editable_text_without_media_assets ... ok
test editing_studio::template_macro::tests::integer_parameters_can_fill_a_text_template ... ok
test editing_studio::template_macro::tests::invalid_quiz_parameters_leave_the_composition_unchanged ... ok
test editing_studio::template_macro::tests::motion_template_update_preserves_collapsed_state_and_hidden_backdrop ... ok
test editing_studio::template_macro::tests::motion_templates_apply_in_both_ratios_with_supported_procedural_patterns ... ok
test editing_studio::template_macro::tests::motion_templates_are_bounded_decomposable_and_support_both_ratios ... ok
test editing_studio::template_macro::tests::optional_asset_with_placeholder_box_fallback_creates_graphic_placeholder ... ok
test editing_studio::template_macro::tests::pooled_track_reuses_a_template_track_outside_its_occupancy ... ok
test editing_studio::template_macro::tests::prune_empty_template_tracks_keeps_referenced_and_occupied_tracks ... ok
test editing_studio::template_macro::tests::quiz_template_inserts_native_clips_in_one_linked_macro ... ok
test editing_studio::template_macro::tests::quiz_template_recipe_keeps_vertical_layout_and_preserves_manual_keyframes ... ok
test editing_studio::template_macro::tests::quiz_template_still_rejects_unsupported_aspect_ratios_without_mutation ... ok
test editing_studio::template_macro::tests::template_update_removes_a_split_suffix_from_the_original_macro_role ... ok
test editing_studio::template_macro::tests::template_update_reuses_clip_ids_and_keeps_omitted_parameters ... ok
test editing_studio::template_macro::tests::title_card_basic_keeps_its_portrait_layout ... ok
test editing_studio::template_macro::tests::track_pooling_allows_dropping_many_templates_with_compact_tracks ... ok
test editing_studio::template_macro::tests::unknown_procedural_motion_patterns_are_rejected ... ok
test editing_studio::template_macro::tests::upgrade_instance_from_v1_to_v2_preserves_compatible_parameters_and_manual_text ... ok
test editing_studio::template_macro::tests::vector_rig_bezier_and_auto_shrink_compile_cleanly ... ok
test editing_studio::template_manifest::tests::fable_css_wave_card_v3_validates_against_schema_and_rust_rules ... ok
test editing_studio::template_manifest::tests::linked_skill_pin_is_optional_but_requires_version_and_valid_digest ... ok
test editing_studio::template_manifest::tests::manifest_accepts_subsecond_and_microsecond_duration_contract ... ok
test editing_studio::template_manifest::tests::quiz_catalog_bundles_three_responsive_templates_for_both_canvas_ratios ... ok
test editing_studio::template_playbook::tests::builtin_motion_collection_compiles_all_six_scenes_with_numbered_title_badges ... ok
test editing_studio::template_playbook::tests::catalog_visible_manifests_hides_bundled_members_and_exposes_collection ... ok
test editing_studio::template_playbook::tests::every_fable_text_parameter_reaches_a_native_clip ... ok
test editing_studio::template_playbook::tests::fable_playbook_inserts_seven_editable_scenes_in_one_group ... ok
test editing_studio::template_playbook::tests::playbook_supports_exact_microsecond_beats_like_1_6s ... ok
test editing_studio::template_playbook::tests::unavailable_playbook_member_does_not_hide_working_scenes ... ok
test editing_studio::template_timing::tests::from_end_keeps_300ms_outro_fixed_when_stretched ... ok
test editing_studio::template_timing::tests::from_start_keeps_220ms_intro_fixed_when_1_6s_stretches_to_4s ... ok
test editing_studio::template_timing::tests::keyframe_collision_on_short_clip_keeps_monotonic_frames ... ok
test editing_studio::template_timing::tests::proportional_clip_span_is_backwards_compatible ... ok
test editing_studio::template_timing::tests::stretch_anchors_both_edges_and_clamps_safely_on_shrink ... ok
test editing_studio::text_audio::tests::a_bus_gain_edit_persists_and_stays_inside_the_console_limits ... ok
test editing_studio::text_audio::tests::add_text_clip_creates_clip_and_treatment_atomically ... ok
test editing_studio::text_audio::tests::add_text_clip_refuses_same_id_without_overwriting ... ok
test editing_studio::text_audio::tests::add_text_clip_with_mismatched_treatment_is_atomic_for_single_edits ... ok
test editing_studio::text_audio::tests::animation_batch_is_atomic_when_one_animation_is_invalid ... ok
test editing_studio::text_audio::tests::audio_envelope_points_outside_the_audible_clip_range_are_reported ... ok
test editing_studio::text_audio::tests::build_recipe_animations_produces_expected_keys_for_all_recipes ... ok
test editing_studio::text_audio::tests::build_recipe_edits_frame_reveal_adds_frame_treatment ... ok
test editing_studio::text_audio::tests::changed_passage_source_requires_review ... ok
test editing_studio::text_audio::tests::composition_deserialization_rejects_aggregate_motion_overages_early ... ok
test editing_studio::text_audio::tests::diagnostics_report_estimated_and_dangling_references ... ok
test editing_studio::text_audio::tests::french_multiline_script_round_trips_and_preserves_unchanged_passages ... ok
test editing_studio::text_audio::tests::generate_clips_from_manual_script_creates_text_clips_and_synchronized_passages ... ok
test editing_studio::text_audio::tests::motion_elements_and_creative_direction_round_trip_and_validate ... ok
test editing_studio::text_audio::tests::older_passage_documents_default_timeline_review_fields ... ok
test editing_studio::text_audio::tests::operation_batches_roll_back_prior_script_changes_when_a_later_edit_fails ... ok
test editing_studio::text_audio::tests::passage_upsert_keeps_pending_timeline_dependencies_until_explicit_review ... ok
test editing_studio::text_audio::tests::reconcile_script_live_updates_in_place_inserts_deletes_and_ripples ... ok
test editing_studio::text_audio::tests::remove_text_clip_cleans_dependents_and_flags_linked_passages ... ok
test editing_studio::text_audio::tests::remove_text_clip_refuses_sequence_members ... ok
test editing_studio::text_audio::tests::review_records_require_the_examined_saved_revision_and_reopen_reviewed_passages ... ok
test editing_studio::text_audio::tests::script_autoclip_appends_after_voiceover_narration ... ok
test editing_studio::text_audio::tests::script_autoclip_does_not_ripple_generated_clips_on_locked_tracks ... ok
test editing_studio::text_audio::tests::script_autoclip_materializes_manual_script_chronologically ... ok
test editing_studio::text_audio::tests::script_autoclip_preserves_newline_until_text_is_entered ... ok
test editing_studio::text_audio::tests::script_autoclip_reestimates_duration_while_text_grows ... ok
test editing_studio::text_audio::tests::script_autoclip_resizes_and_ripples_following_generated_lines ... ok
test editing_studio::text_audio::tests::script_autoclip_respects_locked_sources_and_rejects_locked_edits_atomically ... ok
test editing_studio::text_audio::tests::set_creative_direction_is_validated_and_saved_atomically ... ok
test editing_studio::text_audio::tests::sync_text_audio_from_all_tracks_orders_clips_across_multiple_tracks ... ok
test editing_studio::text_audio::tests::text_audio_v2_defaults_creative_and_motion_fields_for_older_documents ... ok
test editing_studio::text_audio::tests::update_text_clip_requires_an_existing_clip ... ok
test editing_studio::text_audio_proposals::tests::apply_proposal_to_switches_engine_and_stays_atomic ... ok
test editing_studio::text_audio_proposals::tests::dry_run_leaves_composition_unchanged_on_failure ... ok
test editing_studio::text_audio_proposals::tests::ensure_revision_current_refuses_stale_base ... ok
test editing_studio::text_audio_proposals::tests::preview_window_centers_passage_and_clamps_to_duration ... ok
test editing_studio::text_audio_proposals::tests::proposal_set_round_trips_through_serde ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_accepts_comparable_partitions ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_refuses_agent_supplied_previews ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_refuses_duplicate_rendered_results ... ok
test editing_studio::text_audio_proposals::tests::validate_proposal_set_refuses_wrong_target_or_duplicates ... ok
test editing_studio::text_motion_templates::motion_skills_catalog_tests::motion_skills_catalog_loads_all_skills_with_md_and_json ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_export_dry_run_creates_no_file ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_export_from_base64_writes_jpg_and_sanitizes_name ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_export_from_source_image_writes_1280x720_png_with_sha256 ... ok
test editing_studio::thumbnail_composer::tests::thumbnail_request_validation_rejects_bad_schema_and_bounds ... ok
test editing_studio::timeline_edit::lot2_tests::add_text_clip_rejects_unknown_track_locked_track_and_reused_id ... ok
test editing_studio::timeline_edit::lot2_tests::add_text_clip_uses_the_preset_defaults_then_applies_overrides ... ok
test editing_studio::timeline_edit::lot2_tests::ae_compositing_edits_apply_to_text_and_manage_transform_groups ... ok
test editing_studio::timeline_edit::lot2_tests::duplicate_clip_copies_presentation_settings_and_regenerates_keyframes ... ok
test editing_studio::timeline_edit::lot2_tests::duplicate_clip_defaults_to_source_end_and_refuses_video_overlap ... ok
test editing_studio::timeline_edit::lot2_tests::duplicate_text_clip_copies_the_treatment_and_duplicate_image_drops_the_frame_link ... ok
test editing_studio::timeline_edit::lot2_tests::link_and_unlink_clip_groups_follow_the_studio_rules ... ok
test editing_studio::timeline_edit::lot2_tests::lot2_variants_decode_from_the_documented_json ... ok
test editing_studio::timeline_edit::lot2_tests::render_engine_edit_roundtrips_and_validates ... ok
test editing_studio::timeline_edit::lot2_tests::set_audio_clip_updates_fields_and_keeps_fades_inside_the_clip ... ok
test editing_studio::timeline_edit::lot2_tests::update_text_clip_requires_a_field_and_can_clear_the_card ... ok
test editing_studio::timeline_edit::lot3_tests::assemble_video_ab_uses_snake_case_options_and_the_existing_assembler ... ok
test editing_studio::timeline_edit::lot3_tests::image_sequencer_add_rejects_non_images_and_locked_tracks_without_mutation ... ok
test editing_studio::timeline_edit::lot3_tests::image_sequencer_add_update_and_slot_operations_are_atomic ... ok
test editing_studio::timeline_edit::tests::a_single_member_sequence_can_move_on_the_timeline ... ok
test editing_studio::timeline_edit::tests::anchored_text_audio_clip_cannot_be_retimed_as_a_sequence_member ... ok
test editing_studio::timeline_edit::tests::assemble_video_ab_timeline_edit_applies_and_validates_atomically ... ok
test editing_studio::timeline_edit::tests::clip_disable_rejects_empty_and_unknown_selection ... ok
test editing_studio::timeline_edit::tests::clip_disable_toggle_roundtrips_and_follows_split_and_delete ... ok
test editing_studio::timeline_edit::tests::delete_ripple_defaults_to_false_in_agent_json ... ok
test editing_studio::timeline_edit::tests::delete_track_with_clips_removes_track_and_all_associated_clips ... ok
test editing_studio::timeline_edit::tests::delete_track_with_text_passages_exceeding_remaining_duration_prunes_passages_and_validates ... ok
test editing_studio::timeline_edit::tests::deleting_the_last_clip_keeps_its_track_until_explicit_deletion ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_keeps_existing_audio_and_reports_actual_playhead_start ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_places_voiceover_at_the_playhead_on_an_unlocked_track ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_a_duplicate_media_id ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_a_locked_track_without_mutating_composition ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_a_missing_track ... ok
test editing_studio::timeline_edit::tests::direct_asset_insertion_rejects_nonpositive_duration_without_mutation ... ok
test editing_studio::timeline_edit::tests::editing_a_linked_clip_is_rejected_when_another_group_track_is_locked ... ok
test editing_studio::timeline_edit::tests::extract_video_audio_adds_synced_clip_and_silences_source ... ok
test editing_studio::timeline_edit::tests::extract_video_audio_keeps_the_timeline_slot_of_a_sped_up_clip ... ok
test editing_studio::timeline_edit::tests::extract_video_audio_rejects_non_video_and_duplicate_ids ... ok
test editing_studio::timeline_edit::tests::failed_sequence_moves_leave_the_composition_unchanged ... ok
test editing_studio::timeline_edit::tests::fixed_cadence_trim_changes_suffix_without_dropping_slots_or_assets ... ok
test editing_studio::timeline_edit::tests::fixed_cadence_trim_preserves_manual_slots ... ok
test editing_studio::timeline_edit::tests::image_sequencer_boundary_moves_only_between_adjacent_slots ... ok
test editing_studio::timeline_edit::tests::image_sequencer_left_trim_preserves_the_exit_and_inner_slot_boundaries ... ok
test editing_studio::timeline_edit::tests::image_sequencer_move_transfer_and_delete_preserve_assets ... ok
test editing_studio::timeline_edit::tests::image_sequencer_trim_respects_equal_marker_and_voice_sync ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_adjusts_start_time_when_overlapping_existing_voiceover ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_places_voiceover_and_preserves_narration_text ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_rejects_locked_track_without_modifying_composition ... ok
test editing_studio::timeline_edit::tests::insert_tts_clip_rejects_nonexistent_track_without_modifying_composition ... ok
test editing_studio::timeline_edit::tests::invalid_trim_and_video_overlap_leave_composition_unchanged ... ok
test editing_studio::timeline_edit::tests::locked_tracks_reject_clip_edits_and_locked_destinations_reject_transfers ... ok
test editing_studio::timeline_edit::tests::moving_a_linked_clip_marks_its_passage_for_review_even_if_times_still_overlap ... ok
test editing_studio::timeline_edit::tests::moving_a_sequence_member_changes_track_and_preserves_linked_offsets ... ok
test editing_studio::timeline_edit::tests::quiz_clip_can_move_without_unpacking ... ok
test editing_studio::timeline_edit::tests::replace_clip_asset_enforces_kind_and_media_bounds ... ok
test editing_studio::timeline_edit::tests::replace_clip_asset_rebinds_only_the_target_clip ... ok
test editing_studio::timeline_edit::tests::replace_clip_asset_scales_the_slot_with_the_playback_rate ... ok
test editing_studio::timeline_edit::tests::ripple_delete_preserves_video_fit_mode_on_new_video_suffixes ... ok
test editing_studio::timeline_edit::tests::ripple_delete_propagates_source_audio_mute_to_new_video_suffixes ... ok
test editing_studio::timeline_edit::tests::ripple_delete_removes_contained_text_and_splits_crossing_text ... ok
test editing_studio::timeline_edit::tests::ripple_delete_removes_interval_from_continuous_music_and_maps_source_suffix ... ok
test editing_studio::timeline_edit::tests::ripple_delete_trims_audio_clips_on_each_interval_edge_and_clamps_fades ... ok
test editing_studio::timeline_edit::tests::ripple_edit_with_sequencer_is_rejected_atomically ... ok
test editing_studio::timeline_edit::tests::sequence_add_appends_and_reorder_reflows_without_changing_source_or_keys ... ok
test editing_studio::timeline_edit::tests::sequence_add_rejects_collisions_and_reorder_moves_a_linked_overlay ... ok
test editing_studio::timeline_edit::tests::sequence_members_keep_their_layers_and_existing_edits_cannot_break_the_order ... ok
test editing_studio::timeline_edit::tests::sequence_reorder_keeps_unchanged_locked_members_and_links_in_place ... ok
test editing_studio::timeline_edit::tests::set_bounds_validates_the_complete_final_range_atomically ... ok
test editing_studio::timeline_edit::tests::simultaneous_text_clips_with_same_role_across_tracks_never_block_timeline_edits ... ok
test editing_studio::timeline_edit::tests::source_audio_mute_survives_split_and_is_removed_with_a_deleted_segment ... ok
test editing_studio::timeline_edit::tests::split_preserves_source_mapping_and_creates_second_clip ... ok
test editing_studio::timeline_edit::tests::splitting_a_linked_clip_keeps_both_segments_in_the_group ... ok
test editing_studio::timeline_edit::tests::splitting_a_sequence_member_inserts_its_suffix_into_the_same_order ... ok
test editing_studio::timeline_edit::tests::splitting_quiz_clip_returns_atomic_error_without_mutating_composition ... ok
test editing_studio::timeline_edit::tests::text_overlap_on_same_track_auto_stacks_onto_a_free_lane_without_error ... ok
test editing_studio::timeline_edit::tests::track_state_and_metadata_edits_succeed_even_when_text_clips_overlap ... ok
test editing_studio::timeline_edit::tests::trim_and_move_keep_source_offset_and_timeline_position_separate ... ok
test editing_studio::timeline_edit::tests::trim_set_bounds_and_delete_reflow_only_the_sequence_members ... ok
test editing_studio::timeline_edit::tests::trimming_a_linked_audio_source_marks_its_passage_for_review ... ok
test editing_studio::timeline_edit::tests::video_ab_accepts_unaligned_timeline_bounds_and_preserves_source_offsets ... ok
test editing_studio::timeline_edit::tests::video_ab_allows_reversed_roles_and_keeps_the_earlier_pair_position ... ok
test editing_studio::timeline_edit::tests::video_ab_allows_two_occurrences_of_the_same_media_and_keeps_pair_position ... ok
test editing_studio::timeline_edit::tests::video_ab_asymmetric_pattern_alternates_with_custom_durations ... ok
test editing_studio::timeline_edit::tests::video_ab_checks_clip_limit_before_splitting ... ok
test editing_studio::timeline_edit::tests::video_ab_crescendo_pattern_decreases_block_durations ... ok
test editing_studio::timeline_edit::tests::video_ab_keep_audio_a_preserves_audio_on_a_and_mutes_b ... ok
test editing_studio::timeline_edit::tests::video_ab_keeps_long_tail_in_three_second_blocks_after_one_source_ends ... ok
test editing_studio::timeline_edit::tests::video_ab_keeps_partial_source_segments_within_the_original_asset_bounds ... ok
test editing_studio::timeline_edit::tests::video_ab_keeps_partial_tail_blocks_source_in_and_playback_rates ... ok
test editing_studio::timeline_edit::tests::video_ab_preserves_cubic_keyframes_across_frame_aligned_splits ... ok
test editing_studio::timeline_edit::tests::video_ab_preserves_exact_pair_bounds_with_fractional_composition_cadence ... ok
test editing_studio::timeline_edit::tests::video_ab_rejects_ineligible_pairs_without_partial_mutation ... ok
test editing_studio::timeline_edit::tests::video_ab_rejects_missing_media_without_mutating_the_composition ... ok
test editing_studio::timeline_edit::tests::video_ab_six_second_sources_alternate_without_changing_duration_or_audio ... ok
test editing_studio::timeline_edit_lot1::tests::asset_cascade_prunes_cross_track_linked_groups ... ok
test editing_studio::timeline_edit_lot1::tests::asset_cascade_requires_consent_and_removes_references ... ok
test editing_studio::timeline_edit_lot1::tests::creative_cost_profile_can_be_changed ... ok
test editing_studio::timeline_edit_lot1::tests::design_ripple_shifts_later_v1_text_and_sequencers ... ok
test editing_studio::timeline_edit_lot1::tests::design_roll_start_rejects_impossible_previous_minimum_without_panicking ... ok
test editing_studio::timeline_edit_lot1::tests::design_roll_start_uses_nearest_neighbor_and_preserves_previous_minimum ... ok
test editing_studio::timeline_edit_lot1::tests::design_trim_rejects_existing_design_overlap_atomically ... ok
test editing_studio::timeline_edit_lot1::tests::design_trims_keep_minimums_and_manual_timing ... ok
test editing_studio::timeline_edit_lot1::tests::frame_rate_and_dimensions_are_validated_atomically ... ok
test editing_studio::timeline_edit_lot1::tests::track_copy_and_duplicate_are_atomic_and_support_requested_ids ... ok
test editing_studio::timeline_edit_lot1::tests::update_image_clip_distinguishes_omitted_null_and_value_fields ... ok
test editing_studio::timeline_edit_lot1::tests::update_image_clip_rejects_locked_tracks_and_overlaps ... ok
test editing_studio::timeline_edit_lot2::tests::collapse_toggles_once_and_refuses_unknown_instances ... ok
test editing_studio::timeline_edit_lot2::tests::extracting_a_component_keeps_its_layers_free ... ok
test editing_studio::timeline_edit_lot2::tests::extracting_or_removing_a_component_prunes_generated_keyframe_ids ... ok
test editing_studio::timeline_edit_lot2::tests::isolation_keeps_one_component_and_refuses_locked_tracks_atomically ... ok
test editing_studio::timeline_edit_lot2::tests::removing_a_component_withdraws_its_layers_and_empty_track ... ok
test editing_studio::timeline_edit_lot2::tests::removing_an_instance_withdraws_every_layer_and_track ... ok
test editing_studio::timeline_edit_lot2::tests::timeline_edits_delegate_to_the_shared_mutations ... ok
test editing_studio::timeline_images::tests::filter_by_track_visibility_query_and_sort ... ok
test editing_studio::timeline_images::tests::inventory_lists_clips_and_filled_sequencer_slots_chronologically ... ok
test editing_studio::timeline_images::tests::summaries_count_images_and_videos_per_track ... ok
test editing_studio::timeline_recap::tests::a_teaser_needs_three_shots ... ok
test editing_studio::timeline_recap::tests::an_abandoned_teaser_folder_leaves_nothing_behind ... ok
test editing_studio::timeline_recap::tests::config_only_offers_measured_durations ... ok
test editing_studio::timeline_recap::tests::flash_zapping_caps_the_shot_count_and_video_probes_are_median ... ok
test editing_studio::timeline_recap::tests::flash_zapping_samples_evenly_when_rushs_exceed_its_limit ... ok
test editing_studio::timeline_recap::tests::frame_extraction_honours_a_cancellation ... ok
test editing_studio::timeline_recap::tests::hidden_tracks_never_reach_the_teaser ... ok
test editing_studio::timeline_recap::tests::mixed_rushs_plan_every_shot_of_the_style ... ok
test editing_studio::timeline_recap::tests::selected_scope_keeps_only_picked_clips_and_rejects_a_hidden_one ... ok
test editing_studio::timeline_recap::tests::specific_track_must_be_visible ... ok
test editing_studio::timeline_recap_render::tests::a_nine_cell_mosaic_lays_out_a_full_grid ... ok
test editing_studio::timeline_recap_render::tests::a_teaser_without_effects_has_no_audio_clips ... ok
test editing_studio::timeline_recap_render::tests::a_teaser_without_effects_stays_silent ... ok
test editing_studio::timeline_recap_render::tests::composed_teaser_is_a_valid_hyperframes_document ... ok
test editing_studio::timeline_recap_render::tests::cue_duration_never_runs_into_the_next_effect ... ok
test editing_studio::timeline_recap_render::tests::dynamic_mosaic_builds_a_grid_then_hands_the_frame_to_the_centre_cell ... ok
test editing_studio::timeline_recap_render::tests::each_style_brings_its_own_sound_design ... ok
test editing_studio::timeline_recap_render::tests::every_style_keeps_its_animations_inside_their_own_clips ... ok
test editing_studio::timeline_recap_render::tests::filmstrip_slide_shares_one_band_and_travels_left ... ok
test editing_studio::timeline_recap_render::tests::filmstrip_ticks_once_per_cell_as_it_crosses_the_centre ... ok
test editing_studio::timeline_recap_render::tests::flash_zapping_cuts_from_cell_to_cell_without_overlap ... ok
test editing_studio::timeline_recap_render::tests::investigation_cards_tilt_then_close_on_a_white_flash ... ok
test editing_studio::timeline_recap_render::tests::missing_frames_stop_the_recipe_before_any_render ... ok
test editing_studio::timeline_recap_render::tests::perforation_overlay_is_drawn_around_the_visible_band ... ok
test editing_studio::timeline_recap_render::tests::sound_effects_are_truncated_before_the_next_cue_on_the_shared_track ... ok
test editing_studio::timeline_recap_render::tests::teaser_range_is_snapped_to_whole_frames ... ok
test editing_studio::timeline_recap_render::tests::waypoints_collapsing_on_one_frame_keep_the_final_value ... ok
test editing_studio::tts_catalog::tests::test_allowed_voices_count_is_fifteen ... ok
test editing_studio::tts_catalog::tests::test_default_voices_for_all_six_languages ... ok
test editing_studio::tts_catalog::tests::test_fifteen_voice_resolutions ... ok
test editing_studio::tts_catalog::tests::test_french_voices_by_region ... ok
test editing_studio::tts_catalog::tests::test_henri_and_forbidden_voices_excluded ... ok
test editing_studio::vector_rig::grid_wave_tests::omitted_grid_wave_controls_preserve_legacy_defaults ... ok
test editing_studio::vector_rig::grid_wave_tests::validates_and_flattens_path_with_trim_ranges ... ok
test editing_studio::video_capture::tests::format_timecode_works_correctly ... ok
test editing_studio::video_montage_skills::video_montage_skills_tests::video_montage_skills_catalog_loads_all_skills ... ok
test editing_studio::visual_research_skills::visual_research_skills_tests::visual_research_skills_catalog_loads_all_skills ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::capcut_captions_get_a_dedicated_text_track_and_native_clips ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::capcut_import_rejects_a_composition_at_the_track_limit ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::invalid_capcut_caption_batch_does_not_produce_a_candidate ... ok
test editing_studio::workspace::composition_editor::capcut_captions::tests::repeated_capcut_imports_allocate_distinct_track_ids_and_names ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::an_empty_successful_load_creates_a_clean_in_memory_montage ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::blocked_chronology_switch_explains_the_pending_media_operation ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::capcut_insertion_separates_video_text_and_audio_onto_dedicated_tracks_without_overlap ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::chronology_deletes_are_serialized_and_explain_the_pending_operation ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::chronology_rename_duplicate_pin_and_delete_preserve_invariants ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::clicking_new_chronology_creates_chronologie_02_shares_project_assets_and_switches_tabs ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::completed_chronology_delete_clears_only_transient_wait_errors ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::external_composition_sync_cannot_restore_a_pending_deletion ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::failed_initial_montage_save_keeps_it_active_before_creating_the_next_chronology ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::locked_selected_track_does_not_block_media_import_or_default_text_addition ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::switching_chronologies_during_a_save_keeps_newer_edits_on_the_previous_tab ... ok
test editing_studio::workspace::composition_editor::capcut_chronology_tests::track_actions_insert_tracks_immediately_above_and_below_the_reference ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::attributes_move_from_a_video_to_an_image_without_touching_the_media ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::attributes_skip_locked_tracks_and_incompatible_kinds ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::copy_and_paste_attributes_transfers_effects_variations_and_keyframes ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::copy_captures_presentation_speed_variations_and_disabled_state ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::copy_cut_paste_preserves_multi_clip_offsets_and_generates_new_ids ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::cut_copies_then_removes_and_paste_brings_the_clip_back ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::disable_clip_toggles_state_and_persists_across_split ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::disabled_clips_survive_a_copy_and_paste_cycle ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::duplicate_inserts_after_the_selection_and_restores_the_clipboard ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::duplicate_keeps_source_track_even_when_another_track_is_selected ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::extend_stops_at_the_neighbour_and_at_the_end_of_the_source_file ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::extract_audio_creates_a_dedicated_track_when_nothing_is_free ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::extract_audio_uses_a_free_audio_track_and_silences_the_source ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::file_location_needs_a_referenced_media_clip ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::group_and_ungroup_round_trip_on_the_selection ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::narrative_sequence_keeps_timeline_order_and_links_multi_track_selections ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_at_the_playhead_rebuilds_the_clip_with_fresh_identities ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_attributes_clears_variations_that_were_disabled_on_source ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_moves_to_the_next_free_slot_instead_of_overlapping ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_restores_relative_offsets_and_links_across_several_items ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::paste_without_content_reports_an_empty_clipboard ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::replace_single_clip_asset_does_not_mutate_sibling_clips_sharing_old_asset ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::replacement_intent_only_targets_media_clips ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::scene_split_drops_a_frame_apart_candidate_and_refuses_locked_clips ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::scene_split_snaps_absolute_source_times_onto_the_timeline ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::selection_order_follows_the_timeline_and_drops_ghosts ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::sequence_from_a_single_track_does_not_force_a_link ... ok
test editing_studio::workspace::composition_editor::clip_clipboard::tests::toggle_reactivates_only_a_fully_disabled_selection ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_brick_outside_the_gabarit_is_refused ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_brick_visibility_toggle_only_touches_its_own_track ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_folded_gabarit_ne_se_cache_pas_une_piste_quil_ne_partage_pas_seul ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_folded_instance_hides_every_layer_but_its_master ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_refused_drop_leaves_the_montage_untouched ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_selection_of_text_layers_saves_as_a_custom_gabarit ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_selection_that_is_not_a_motion_gabarit_is_refused ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::a_slug_keeps_letters_and_digits_and_never_starts_on_a_separator ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::all_five_motion_templates_drop_at_requested_time_alongside_long_sequence_track ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::dropping_a_gabarit_creates_linked_native_layers ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::dropping_a_quiz_template_in_landscape_uses_split_screen_and_extracts_bricks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::extracting_a_brick_poses_one_free_track_without_a_template_instance ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::mosaic_and_scoreboard_quiz_templates_drop_in_both_ratios_toggle_backdrop_and_extract_bricks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::moving_motion_template_group_updates_instance_start_for_subsequent_parameter_edits ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::removing_an_instance_withdraws_its_layers_and_their_tracks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::switching_aspect_ratio_automatically_relayouts_quiz_templates_and_undoes_cleanly ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::the_drop_preview_snaps_to_the_frame_grid_and_refuses_unusable_tracks ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::the_scene_catalogue_unifies_motion_title_and_quiz ... ok
test editing_studio::workspace::composition_editor::motion_template_clip::tests::updating_motion_template_parameters_preserves_backdrop_visibility_and_unfolded_state ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::legacy_quiz_flag_migration_preserves_missing_and_unrecognized_flags_as_none ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::legacy_quiz_template_can_be_restored_as_one_clip_and_undone ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::quiz_drop_supports_portrait_and_landscape_but_rejects_other_ratios ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::quiz_scanner_stays_a_single_editable_clip_until_the_user_explodes_it ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::unpack_landscape_quiz_uses_split_screen_geometry ... ok
test editing_studio::workspace::composition_editor::quiz_clip::tests::unpack_replaces_quiz_with_valid_linked_native_layers ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_baked_teaser_lands_on_its_own_track_at_the_playhead ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_hidden_teaser_track_is_refused_too ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_locked_teaser_track_is_refused_and_leaves_the_montage_untouched ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_rejected_teaser_deletes_the_file_it_had_copied_into_the_montage ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_second_teaser_reuses_the_track_and_a_replacement_keeps_the_position ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_stale_revision_rejects_the_teaser_without_touching_the_montage ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::a_teaser_beyond_the_document_horizon_is_rejected ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::an_abandoned_render_drops_the_copy_it_had_made ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::deleting_the_teaser_clip_forgets_the_recipe_that_made_it ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::deleting_the_teaser_track_forgets_every_recipe_it_carried ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::the_inserted_clip_carries_the_recipe_that_produced_it ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::the_insertion_never_moves_the_playhead_the_user_parked ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::two_teasers_cannot_overlap_on_the_teaser_track ... ok
test editing_studio::workspace::composition_editor::recap_clip::tests::undo_restores_the_document_and_keeps_the_source_rushes_selected ... ok
test editing_studio::workspace::composition_editor::tests::a_locked_track_never_receives_a_dropped_text_preset ... ok
test editing_studio::workspace::composition_editor::tests::a_preset_clip_and_its_treatment_undo_as_one_step ... ok
test editing_studio::workspace::composition_editor::tests::an_open_file_dialog_or_media_import_blocks_rendering ... ok
test editing_studio::workspace::composition_editor::tests::audio_trims_keep_at_least_one_frame_of_the_clip ... ok
test editing_studio::workspace::composition_editor::tests::broll_assembly_commits_once_and_undo_restores_the_original_composition ... ok
test editing_studio::workspace::composition_editor::tests::broll_assembly_is_rejected_while_a_media_import_is_pending ... ok
test editing_studio::workspace::composition_editor::tests::candidate_collision_search_uses_effective_anchored_audio_position ... ok
test editing_studio::workspace::composition_editor::tests::creating_a_track_from_a_timeline_drag_is_one_undoable_move ... ok
test editing_studio::workspace::composition_editor::tests::deleting_locked_non_sequence_clip_is_not_blocked_by_existing_text_overlap ... ok
test editing_studio::workspace::composition_editor::tests::design_frame_ripple_trim_persists_the_clip_duration_and_shifts_following_v1_frames ... ok
test editing_studio::workspace::composition_editor::tests::dragging_last_clip_off_track_keeps_empty_track_and_undo_restores_clip ... ok
test editing_studio::workspace::composition_editor::tests::dragging_text_clip_over_same_track_auto_stacks_on_drop_and_trim_clamps_to_neighbor ... ok
test editing_studio::workspace::composition_editor::tests::dropping_a_preset_on_a_free_text_track_reuses_that_track ... ok
test editing_studio::workspace::composition_editor::tests::dropping_a_preset_on_a_new_track_selects_the_inserted_clip ... ok
test editing_studio::workspace::composition_editor::tests::dropping_an_image_replaces_one_sequencer_slot_and_is_undoable ... ok
test editing_studio::workspace::composition_editor::tests::dropping_asset_on_new_track_preserves_other_empty_tracks_and_undo_restores_state ... ok
test editing_studio::workspace::composition_editor::tests::dropping_video_on_another_track_preserves_cross_track_overlap ... ok
test editing_studio::workspace::composition_editor::tests::empty_tracks_survive_activation_and_reload_for_explicit_management ... ok
test editing_studio::workspace::composition_editor::tests::every_text_preset_builds_a_validation_ready_clip ... ok
test editing_studio::workspace::composition_editor::tests::failed_composition_load_is_visible_and_does_not_mark_the_project_loaded ... ok
test editing_studio::workspace::composition_editor::tests::generated_candidate_moves_after_existing_voiceover_on_another_track ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_rejects_busy_editor_states ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_rejects_changed_project_or_composition ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_rejects_replaced_wav_before_commit ... ok
test editing_studio::workspace::composition_editor::tests::generated_gemini_voiceover_requires_one_unlocked_voice_track ... ok
test editing_studio::workspace::composition_editor::tests::imported_video_is_placed_after_an_overlapping_clip ... ok
test editing_studio::workspace::composition_editor::tests::invalidating_preview_manifest_refreshes_the_player_without_marking_dirty ... ok
test editing_studio::workspace::composition_editor::tests::known_unavailable_asset_cannot_be_dropped_into_timeline ... ok
test editing_studio::workspace::composition_editor::tests::locked_selected_track_does_not_block_imported_asset_placement ... ok
test editing_studio::workspace::composition_editor::tests::media_and_text_insertions_can_reuse_gaps_beside_a_narrative_sequence ... ok
test editing_studio::workspace::composition_editor::tests::media_operations_lock_undo_and_redo ... ok
test editing_studio::workspace::composition_editor::tests::media_path_status_tracks_same_path_metadata_changes_without_hashing ... ok
test editing_studio::workspace::composition_editor::tests::moving_a_linked_mixed_group_preserves_offsets_and_avoids_video_overlap ... ok
test editing_studio::workspace::composition_editor::tests::moving_linked_video_onto_an_overlapping_linked_video_is_rejected ... ok
test editing_studio::workspace::composition_editor::tests::moving_linked_video_to_a_full_track_keeps_the_group_unchanged ... ok
test editing_studio::workspace::composition_editor::tests::moving_video_clip_snaps_to_the_nearest_non_overlapping_slot ... ok
test editing_studio::workspace::composition_editor::tests::moving_video_clip_to_another_track_uses_that_tracks_free_slots ... ok
test editing_studio::workspace::composition_editor::tests::moving_video_to_a_full_track_keeps_its_original_track_and_position ... ok
test editing_studio::workspace::composition_editor::tests::multi_clip_selection_and_batch_deletion_in_single_undo_step ... ok
test editing_studio::workspace::composition_editor::tests::narrative_sequence_blocks_only_its_own_clip_ranges_and_track ... ok
test editing_studio::workspace::composition_editor::tests::poll_file_dialog_queues_multiple_selected_media_paths ... ok
test editing_studio::workspace::composition_editor::tests::proposal_preview_locks_edits_and_project_switching ... ok
test editing_studio::workspace::composition_editor::tests::quiz_clip_is_atomic_until_it_is_unpacked ... ok
test editing_studio::workspace::composition_editor::tests::rapid_inspector_edits_are_one_undo_step ... ok
test editing_studio::workspace::composition_editor::tests::read_only_compositions_refuse_text_presets ... ok
test editing_studio::workspace::composition_editor::tests::regeneration_shifts_an_anchored_candidate_when_the_new_take_would_overlap ... ok
test editing_studio::workspace::composition_editor::tests::rename_chronology_preserves_unsaved_active_edits ... ok
test editing_studio::workspace::composition_editor::tests::replacement_commit_is_rejected_if_source_is_available_again ... ok
test editing_studio::workspace::composition_editor::tests::replacement_source_identity_includes_path_hash_and_kind ... ok
test editing_studio::workspace::composition_editor::tests::selected_clip_on_locked_track_can_be_deleted_and_undone ... ok
test editing_studio::workspace::composition_editor::tests::selected_images_create_one_undoable_sequencer_in_selection_order ... ok
test editing_studio::workspace::composition_editor::tests::sequencer_timeline_drag_moves_trims_both_edges_and_undoes_atomically ... ok
test editing_studio::workspace::composition_editor::tests::snapping_moves_a_clip_edge_to_the_playhead_within_pixel_tolerance ... ok
test editing_studio::workspace::composition_editor::tests::stale_target_track_uses_source_track_collision_checks ... ok
test editing_studio::workspace::composition_editor::tests::text_audio_content_is_restored_by_composition_undo_and_redo ... ok
test editing_studio::workspace::composition_editor::tests::text_cannot_be_added_beyond_the_maximum_composition_duration ... ok
test editing_studio::workspace::composition_editor::tests::timeline_drag_rejection_tracks_narrative_sequence_collisions ... ok
test editing_studio::workspace::composition_editor::tests::timeline_drop_does_not_exceed_the_track_limit ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_clears_active_composition_removed_remotely ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_clears_its_error_after_success ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_does_not_overwrite_unsaved_local_edits ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_ignores_disconnected_stale_worker ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_preserves_existing_error_when_reporting_failure ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_preserves_selection_and_playhead ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_reports_disconnected_worker ... ok
test editing_studio::workspace::composition_editor::tests::timeline_external_refresh_reports_failure_without_replacing_composition ... ok
test editing_studio::workspace::composition_editor::tests::timeline_toolbar_capabilities_match_the_full_selection_and_edit_state ... ok
test editing_studio::workspace::composition_editor::tests::trim_gesture_cannot_create_a_track ... ok
test editing_studio::workspace::composition_editor::tests::trimming_audio_end_cannot_exceed_source_duration ... ok
test editing_studio::workspace::composition_editor::tests::trimming_audio_start_cannot_move_before_source_zero ... ok
test editing_studio::workspace::composition_editor::tests::tts_asset_insertion_failure_leaves_the_audio_asset_and_existing_clips_untouched ... ok
test editing_studio::workspace::composition_editor::tests::tts_asset_insertion_is_undoable_and_redoable ... ok
test editing_studio::workspace::composition_editor::tests::undo_and_redo_keep_the_latest_persisted_revision ... ok
test editing_studio::workspace::composition_editor::tests::undo_clears_a_clip_selection_removed_by_history ... ok
test editing_studio::workspace::composition_editor::tests::video_ab_assembly_is_one_undoable_and_redoable_composition_edit ... ok
test editing_studio::workspace::composition_editor::tests::video_trims_keep_at_least_one_frame_of_the_clip ... ok
test editing_studio::workspace::composition_editor::tests::video_variation_batch_is_one_undoable_edit_and_rejects_locked_tracks ... ok
test editing_studio::workspace::composition_editor::tests::voiceover_candidate_validation_is_undoable_and_clears_its_solo ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::capture_refuses_an_empty_track ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::capture_reports_detached_design_frames_and_assets ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::editor_copy_then_paste_is_one_undo_step ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_as_new_track_preserves_timecodes_and_detaches_frames ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_at_playhead_keeps_relative_offsets ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_into_another_composition_adds_missing_assets_once ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::paste_refuses_locked_destination_and_track_limit ... ok
test editing_studio::workspace::composition_editor::track_clipboard::tests::unique_track_name_adds_a_copy_suffix ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::active_render_from_another_project_is_still_reported ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::automatic_preview_defaults_to_first_180_seconds_only_above_ten_minutes ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::extreme_portrait_and_landscape_previews_reject_aspect_distortion ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::interrupted_finalizer_keeps_published_render_visible_and_reports_residual_files ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::preview_range_accepts_180_seconds_and_rejects_a_longer_range ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::published_render_survives_residual_cleanup_failure ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::queued_full_render_blocks_duplicates_and_can_be_cancelled_before_start ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::queued_render_snapshot_rejects_project_composition_and_revision_changes ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::rejected_start_does_not_replace_a_running_render_status ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_limits_accept_a_one_hour_1080p_60_fps_composition ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_limits_allow_hyperframes_and_keep_unqualified_pixi_motion_blocked ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_residual_cleanup_failure_preserves_primary_error ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::render_status_is_visible_only_for_its_project ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::renderer_ownership_requires_exact_active_preview_not_final_render ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::residual_path_scan_drops_missing_files_and_retains_present_files ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::short_preview_limits_use_range_duration_for_a_composition_over_one_hour ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::targeted_preview_passes_its_desktop_session_to_the_renderer ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::targeted_preview_passes_source_duration_to_the_renderer ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::targeted_preview_requires_the_same_clean_composition_and_edit_generation ... ok
test editing_studio::workspace::composition_render::preview_freshness_tests::worker_confirmation_removes_missing_residual_paths_from_running_status ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::audio_only_or_invalid_work_area_scope_cannot_create_a_blank_preview ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::scoped_preview_ignores_excluded_hyperframes_limits_but_full_render_keeps_them ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::work_area_preview_filters_unselected_tracks_without_mutating_the_source ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::work_area_preview_prunes_excluded_clip_metadata_and_only_clip_anchors ... ok
test editing_studio::workspace::composition_render::work_area_preview_scope_tests::work_area_preview_scopes_and_recognizes_image_sequencers ... ok
test editing_studio::workspace::composition_silence::tests::silence_analysis_params_enforce_supported_bounds ... ok
test editing_studio::workspace::composition_silence::tests::voice_analysis_reads_only_the_requested_timeline_overlap ... ok
test editing_studio::workspace::composition_silence::tests::voice_pause_anchors_require_speech_to_resume_after_the_silence ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_accepts_hyperframes_without_silent_fallback ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_refuses_stale_revision_without_partial_write ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_rolls_back_composition_and_keeps_previews_if_status_write_fails ... ok
test editing_studio::workspace::creative_proposals::tests::apply_proposal_saves_variant_and_cleans_rejected_previews ... ok
test editing_studio::workspace::creative_proposals::tests::deferred_preview_cleanup_keeps_the_directory_when_report_is_missing_or_mismatched ... ok
test editing_studio::workspace::creative_proposals::tests::discard_proposal_set_removes_manifest_and_previews ... ok
test editing_studio::workspace::creative_proposals::tests::failed_active_pointer_delete_keeps_manifest_and_previews ... ok
test editing_studio::workspace::creative_proposals::tests::failed_active_pointer_update_keeps_the_previous_set_and_previews ... ok
test editing_studio::workspace::creative_proposals::tests::failed_preview_manifest_write_compensates_only_the_unrecorded_preview ... ok
test editing_studio::workspace::creative_proposals::tests::failed_previous_manifest_delete_rolls_back_registration_and_keeps_previews ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_after_replacement_is_compensated_without_resurrecting_old_set ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_result_cannot_reopen_an_applied_set ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_write_conflicts_with_apply_instead_of_reopening_its_snapshot ... ok
test editing_studio::workspace::creative_proposals::tests::late_preview_write_conflicts_with_replacement_without_resurrecting_old_set ... ok
test editing_studio::workspace::creative_proposals::tests::post_commit_cleanup_error_says_apply_was_already_committed ... ok
test editing_studio::workspace::creative_proposals::tests::proposal_preview_artifacts_are_confined_to_the_expected_run_directory ... ok
test editing_studio::workspace::creative_proposals::tests::register_and_load_active_set_round_trips ... ok
test editing_studio::workspace::creative_proposals::tests::registering_a_new_set_replaces_the_previous_one ... ok
test editing_studio::workspace::creative_proposals::tests::registration_refuses_a_composition_revision_changed_before_the_transaction ... ok
test editing_studio::workspace::creative_proposals::tests::registration_refuses_to_replace_a_set_after_its_active_pointer_snapshot_goes_stale ... ok
test editing_studio::workspace::creative_proposals::tests::replacing_applied_set_removes_its_retained_preview ... ok
test editing_studio::workspace::creative_proposals::tests::stale_discard_cannot_clear_a_replacement_set_pointer ... ok
test editing_studio::workspace::creative_proposals::tests::timed_out_preview_cleanup_waits_for_its_late_terminal_report ... ok
test editing_studio::workspace::design_composition_sync::tests::nearest_pause_inside_quarter_frame_window_is_snapped ... ok
test editing_studio::workspace::design_composition_sync::tests::new_scene_frame_starts_after_existing_manual_frame_clips ... ok
test editing_studio::workspace::design_composition_sync::tests::one_voice_clip_per_scene_uses_the_scene_voice_bounds ... ok
test editing_studio::workspace::design_composition_sync::tests::pauses_outside_tolerance_do_not_change_equal_distribution ... ok
test editing_studio::workspace::design_composition_sync::tests::scenes_are_not_assigned_guessed_voice_intervals_when_counts_differ ... ok
test editing_studio::workspace::design_composition_sync::tests::three_frames_are_distributed_over_one_voice_interval_without_gaps ... ok
test error_contract_tests::cli_error_adapter_preserves_versioned_codes_messages_and_retryability ... ok
test error_contract_tests::ui_v2_is_default_with_cli_and_bridge_preserved ... ok
test google_drive::api_v3::tests::api_v3_end_to_end_probe_push_and_pull_google_doc_as_markdown ... ok
test google_drive::api_v3::tests::api_v3_uses_resumable_upload_for_large_media_files ... ok
test google_drive::auto_sync::tests::auto_sync_cycle_pushes_new_files_then_reports_up_to_date ... ok
test google_drive::auto_sync::tests::fallback_switches_to_desktop_folder_when_api_v3_is_not_configured ... ok
test google_drive::editing_bridge::tests::exports_lightweight_editing_context_rhythm_audit_and_contact_sheet_idempotently ... ok
test google_drive::editing_bridge::tests::imports_gemini_proposal_non_destructively_into_new_chronology ... ok
test google_drive::engine::tests::default_bridge_syncs_docs_and_contact_sheet_without_pushing_raw_media ... ok
test google_drive::engine::tests::gdoc_shortcuts_and_unsafe_remote_extensions_are_reported_not_pulled ... ok
test google_drive::engine::tests::info_md_is_protected_against_remote_overwrite_even_with_keep_remote ... ok
test google_drive::engine::tests::pull_imports_gemini_edits_and_new_markdown_files ... ok
test google_drive::engine::tests::stale_plan_digest_blocks_apply ... ok
test google_drive::engine::tests::three_way_conflict_is_detected_and_copy_conflict_preserves_local ... ok
test google_drive::oauth::tests::authorize_url_uses_full_drive_scope_for_gemini_visibility ... ok
test google_drive::oauth::tests::callback_query_validates_state_and_handles_errors ... ok
test google_drive::oauth::tests::parses_desktop_installed_client_json_and_rejects_web_client ... ok
test google_drive::oauth::tests::pkce_pair_generates_distinct_verifier_and_s256_challenge ... ok
test google_drive::tests::api_v3_pkce_authorize_url_uses_drive_scope_and_s256 ... ok
test google_drive::tests::quick_sync_pushes_in_one_click_then_reports_up_to_date ... ok
test google_drive::tests::sanitize_drive_folder_name_preserves_folder_id_and_strips_windows_forbidden_chars ... ok
test google_drive::tests::sqlite_persists_google_drive_config_and_migrates_v1_to_5min_editing_bridge ... ok
test host_window::tests::host_rect_intersect_partial_and_disjoint ... ok
test host_window::tests::host_rect_min_max_and_edges ... ok
test host_window::tests::host_wakeup_noop_is_safe ... ok
test host_window::tests::host_wakeup_request_repaint_after_wakes_for_short_delays_only ... ok
test hyperframes_cli_resources::tests::references_are_complete_and_exports_preserve_user_files_and_reuse_verified_bytes ... ok
test hyperframes_studio::tests::active_hyperframes_error_is_state_not_sticky_event_feedback ... ok
test hyperframes_studio::tests::changing_project_clears_old_error_notice_but_keeps_queued_events ... ok
test hyperframes_studio::tests::hyperframes_errors_are_forwarded_once_to_the_shared_browser_panel ... ok
test hyperframes_studio::tests::notice_error_remains_pending_after_a_success_notice ... ok
test hyperframes_studio::tests::switching_project_discards_pending_startup_and_old_endpoint ... ok
test layout::tests::a_visible_but_empty_legacy_right_dock_does_not_open_during_migration ... ok
test layout::tests::hidden_legacy_right_dock_does_not_open_an_empty_panel ... ok
test layout::tests::hidden_panel_cannot_restore_an_expanded_layout ... ok
test layout::tests::new_preferences_start_with_one_hidden_bottom_panel ... ok
test layout::tests::panel_dimensions_are_bounded_and_reject_non_finite_values ... ok
test layout::tests::panel_view_usage_round_trips_and_invalid_usage_does_not_discard_layout ... ok
test layout::tests::shell_layout_preferences_round_trip_through_desktop_settings ... ok
test layout::tests::version_four_settings_round_trip_without_legacy_keys ... ok
test layout::tests::version_one_bottom_terminal_migration_keeps_its_height_and_visibility ... ok
test layout::tests::version_two_migration_keeps_terminal_position_visibility_and_size ... ok
test media::tests::closed_catalog_validation_recomputes_classification_and_rejects_broken_lineage ... ok
test media::tests::project_summary_json_uses_the_web_schema_and_is_recomputed_from_segments ... ok
test media::tests::reconciles_sources_without_losing_existing_classification ... ok
test media::tests::search_matches_case_insensitive_terms_across_provenance_fields ... ok
test media::tests::source_segments_and_derivatives_keep_lineage_and_origin ... ok
test media::tests::summary_stays_unclassified_until_media_segments_are_declared ... ok
test migration::tests::failed_blob_cleanup_is_reported_without_masking_import_error ... ok
test migration::tests::imports_browser_archive_files_and_keeps_d1_as_current_version ... ok
test migration::tests::imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts ... ignored, importe uniquement une sauvegarde du D1 local; définir TRACK_CONTENT_TEST_D1_SOURCE
test migration::tests::iso_timestamp_parser_rejects_impossible_calendar_dates ... ok
test migration::tests::preview_and_import_are_read_only_idempotent_and_preserve_exact_link ... ok
test migration::tests::refuses_import_if_source_changed_after_preview ... ok
test migration_tests::browser_import_backfills_indexed_schema_for_legacy_receipts_without_replaying_data ... ok
test migration_tests::browser_import_keeps_current_run_when_its_updated_at_is_ambiguous ... ok
test migration_tests::browser_import_keeps_divergent_browser_revision_beside_d1_current_revision ... ok
test migration_tests::browser_import_keeps_updated_run_as_current_and_preserves_prior_version ... ok
test migration_tests::browser_import_preserves_source_media_and_exact_links_and_is_idempotent ... ok
test migration_tests::browser_import_recognizes_identical_run_across_distinct_archives_as_replay ... ok
test migration_tests::browser_import_rollback_removes_only_blobs_created_by_the_failed_run ... ok
test migration_tests::d1_fingerprint_covers_history_rows_and_owner_columns ... ok
test migration_tests::d1_import_blocks_conflicting_existing_capcut_link_and_reports_it ... ok
test migration_tests::d1_import_blocks_every_project_when_the_source_reuses_a_draft_id ... ok
test migration_tests::d1_import_blocks_same_capcut_draft_when_its_title_differs ... ok
test migration_tests::d1_import_preserves_project_history_as_non_current_revisions_and_replays_idempotently ... ok
test migration_tests::d1_import_reports_when_new_title_would_invalidate_local_capcut_link ... ok
test motion::tests::dynamic_fields_and_defaults_match_web_templates ... ok
test motion::tests::embedded_catalog_keeps_all_web_sequences_and_controls ... ok
test motion::tests::imports_existing_web_configuration_and_preserves_project_settings ... ok
test motion::tests::motion_cli_request_is_versioned_and_closed_and_asset_paths_are_scoped ... ok
test motion::tests::motion_disk_receipt_must_preserve_the_approved_estimate ... ok
test motion::tests::motion_receipt_resources_must_match_the_registered_render_plan ... ok
test motion::tests::motion_snapshots_reject_unknown_projects_options_and_templates ... ok
test motion_templates::tests::automation_recipe_exports_full_template_automation_and_pipeline_metadata ... ok
test motion_templates::tests::embedded_catalog_has_all_123_source_templates_and_categories ... ok
test motion_templates::tests::fixed_cadence_checks_exact_slot_count_and_preflight_requires_sources ... ok
test motion_templates::tests::provided_image_storyboard_supports_add_remove_and_reordering_without_losing_media ... ok
test motion_templates::tests::template_switch_preserves_existing_media_captions_and_nondefault_title ... ok
test offscreen_renderer_contract::tests::renderer_run_id_uses_the_shared_ascii_grammar_and_160_character_limit ... ok
test offscreen_renderer_contract::tests::renderer_url_binds_the_expected_project_and_preserves_the_studio_snapshot ... ok
test offscreen_renderer_contract::tests::renderer_url_rejects_noncanonical_origins_and_ambiguous_claims ... ok
test project_media_paths::tests::default_root_is_sibling_of_canonical_project_directory ... ok
test project_media_paths::tests::folder_id_and_category_reject_path_injection ... ok
test project_media_paths::tests::generated_voice_resolves_a_basename_only_inside_its_hub_category ... ok
test project_media_paths::tests::media_root_overrides_are_outside_forbidden_project_directories ... ok
test project_media_paths::tests::override_requires_an_absolute_non_traversing_path ... ok
test project_media_paths::tests::project_id_lookup_reads_only_canonical_info_identity ... ok
test project_media_paths::tests::standard_tree_creation_rejects_symlink_components_when_supported ... ok
test project_registry_sync::tests::explicit_active_status_overrides_historical_archived_link_state ... ok
test project_root::test_env::project_root_env_guard_restores_previous_value_and_serializes ... ok
test quiz_video::tests::exposes_three_country_presets_and_three_templates ... ok
test script_bridge::process_path_tests::node_process_paths_preserve_drive_unc_and_unicode ... ok
test script_bridge::tests::installed_runtime_path_exposes_bundled_tools_and_ffmpeg ... ok
test script_bridge::tests::malformed_stdout_response_emits_bridge_error_with_line_context ... ok
test script_bridge::tests::release_runtime_requires_bundled_node_while_development_can_use_path ... ok
test script_bridge::tests::stderr_read_error_is_recorded_and_stops_the_reader ... ok
test script_bridge::tests::stderr_reader_bounds_long_lines_and_continues_draining ... ok
test script_bridge::tests::stderr_reader_does_not_mark_a_line_at_the_limit_as_truncated ... ok
test script_bridge::tests::stderr_reader_keeps_draining_after_non_utf8_diagnostic_bytes ... ok
test script_bridge::tests::stdout_read_error_emits_bridge_error_with_cause ... ok
test services::audacity::tests::audacity_stdout_json_parses_latest_valid_stdout_entry ... ok
test services::audacity::tests::audacity_stdout_json_rejects_oversized_run_files_payload ... ok
test services::audacity::tests::validate_audacity_project_path_requires_regular_aup3_file ... ok
test services::context_share::comparison::tests::comparison_bundle_writes_montage_and_example_pngs_and_prompt ... ok
test services::context_share::comparison::tests::comparison_payload_clamps_eof_to_the_last_decodable_example_frame ... ok
test services::context_share::tests::bundle_has_versioned_manifest_absolute_paths_and_copy_reference ... ok
test services::context_share::tests::invalid_storage_path_does_not_return_a_success_bundle ... ok
test services::context_share::tests::missing_project_and_empty_selection_are_rejected ... ok
test services::context_share::tests::review_instant_keeps_exact_version_and_frame_metadata ... ok
test services::context_share::tests::selected_clip_fallback_works_without_a_multi_target_snapshot ... ok
test services::context_share::tests::selection_freezes_dirty_revision_and_exact_video_source_overlap ... ok
test services::context_share::tests::stale_selection_snapshot_for_another_project_is_rejected ... ok
test services::context_share::tests::target_time_and_capture_date_are_machine_readable ... ok
test sites::bookmarks::tests::accepts_a_valid_intentionally_empty_browser_tree ... ok
test sites::bookmarks::tests::accepts_local_host_shortcuts_and_rejects_unsafe_schemes ... ok
test sites::bookmarks::tests::corrupt_bookmarks_file_is_rejected_without_a_partial_tree ... ok
test sites::bookmarks::tests::migration_command_queue_reports_full_and_disconnected_without_waiting ... ok
test sites::bookmarks::tests::migration_journal_rejects_unknown_states_and_invalid_progress ... ok
test sites::bookmarks::tests::migration_result_is_acknowledged_only_when_durable_progress_proves_it ... ok
test sites::bookmarks::tests::migration_verification_requires_the_ordered_imported_sequence ... ok
test sites::bookmarks::tests::reads_the_chromium_bookmarks_file_format_with_ordered_names ... ok
test sites::bookmarks::tests::rejects_missing_roots_and_malformed_nodes ... ok
test sites::browser_sessions::tests::catalogue_round_trips_and_future_version_is_preserved_on_refusal ... ok
test sites::browser_sessions::tests::creation_and_rename_keep_stable_ids_and_normalized_unique_names ... ok
test sites::browser_sessions::tests::stale_catalog_writer_cannot_overwrite_another_window_update ... ok
test sites::browser_tabs::tests::clear_refuses_future_and_unknown_session_snapshots_without_removing_bytes ... ok
test sites::browser_tabs::tests::invalid_unknown_session_and_future_version_are_refused_without_rewrite ... ok
test sites::browser_tabs::tests::schema_one_migrates_all_pages_to_default ... ok
test sites::browser_tabs::tests::snapshot_keeps_page_order_sessions_and_selected_index ... ok
test sites::browser_tabs::tests::snapshot_rejects_empty_oversized_and_invalid_selection ... ok
test sites::flow_browser::controller::downloads::tests::destination_is_frozen_before_transfer_completion_and_cancellation_is_durable ... ok
test sites::flow_browser::controller::downloads::tests::download_receipts_are_atomic_and_keep_the_previous_destination_until_replaced ... ok
test sites::flow_browser::controller::page_stream::tests::a_page_transfer_is_read_in_chunks_and_released_after_eof ... ok
test sites::flow_browser::controller::page_stream::tests::malformed_cdp_chunk_fails_the_reader_and_still_releases_its_remote_object ... ok
test sites::flow_browser::controller::page_stream::tests::page_chunks_reject_invalid_base64_inconsistent_sizes_and_oversized_blocks ... ok
test sites::flow_browser::controller::page_stream::tests::page_stream_import_is_project_scoped_durable_and_retry_preserves_the_batch_byte_total ... ignored, fixture locale isolée : TRACK_CONTENT_DESKTOP_DATA_DIR et LOCALAPPDATA doivent être sous work/
test sites::flow_browser::controller::target_binding_tests::closed_targets_and_authentication_pages_fail_closed ... ok
test sites::flow_browser::controller::target_binding_tests::duplicate_urls_do_not_allow_another_target_or_profile ... ok
test sites::flow_browser::controller::tests::choosing_a_destination_preserves_a_projectless_selection ... ok
test sites::flow_browser::controller::tests::deferred_import_never_moves_to_another_page_or_a_new_selection ... ok
test sites::flow_browser::controller::tests::deferred_import_snapshot_rejects_replaced_media_even_when_count_is_unchanged ... ok
test sites::flow_browser::controller::tests::import_busy_and_transport_errors_preserve_selected_media_for_retry ... ok
test sites::flow_browser::controller::tests::import_error_without_receipt_clears_the_false_recovery_action ... ok
test sites::flow_browser::controller::tests::manual_download_origin_tracks_only_the_active_main_frame_navigation ... ok
test sites::flow_browser::controller::tests::page_changes_do_not_unlock_an_import_before_its_result_arrives ... ok
test sites::flow_browser::controller::tests::picker_snapshot_keeps_temporary_source_scheme_and_retry_index ... ok
test sites::flow_browser::controller::tests::project_switch_clears_download_destination_before_worker_snapshot ... ok
test sites::flow_browser::controller::tests::projectless_download_requests_a_destination_and_keeps_selection ... ok
test sites::flow_browser::controller::tests::selection_phase_reports_busy_and_keeps_the_one_click_import_available ... ok
test sites::flow_browser::controller::tests::stale_import_progress_verification_and_errors_do_not_replace_current_state ... ok
test sites::flow_browser::controller::tests::stale_page_or_project_selection_events_do_not_replace_current_choices ... ok
test sites::flow_browser::embed::browser_job::tests::__browser_job_probe ... ok
test sites::flow_browser::embed::browser_job::tests::closing_job_terminates_root_and_same_executable_descendant ... ok
test sites::flow_browser::embed::protocol::offscreen_renderer_contract::tests::renderer_run_id_uses_the_shared_ascii_grammar_and_160_character_limit ... ok
test sites::flow_browser::embed::protocol::offscreen_renderer_contract::tests::renderer_url_binds_the_expected_project_and_preserves_the_studio_snapshot ... ok
test sites::flow_browser::embed::protocol::offscreen_renderer_contract::tests::renderer_url_rejects_noncanonical_origins_and_ambiguous_claims ... ok
test sites::flow_browser::embed::protocol::tests::bounds_carries_a_revision_and_presentation_ack_is_versioned ... ok
test sites::flow_browser::embed::protocol::tests::download_start_carries_its_page_and_start_time ... ok
test sites::flow_browser::embed::protocol::tests::legacy_config_does_not_enable_the_windowless_preview ... ok
test sites::flow_browser::embed::protocol::tests::occlusion_rect_is_clipped_to_the_viewport ... ok
test sites::flow_browser::embed::protocol::tests::renderer_authorization_command_and_ack_keep_all_correlation_ids ... ok
test sites::flow_browser::embed::protocol::tests::stale_presentation_events_and_bounds_are_rejected ... ok
test sites::flow_browser::embed::protocol::tests::startup_restore_accepts_only_a_valid_multi_page_selection ... ok
test sites::flow_browser::embed::tests::authenticated_hello_requires_matching_schema_token_and_pid ... ok
test sites::flow_browser::embed::tests::close_before_authenticated_hello_waits_for_handshake ... ok
test sites::flow_browser::embed::tests::each_browser_attempt_gets_a_distinct_preserved_log_directory ... ok
test sites::flow_browser::embed::tests::queued_download_events_survive_navigation_event_bursts ... ok
test sites::flow_browser::embed::tests::runtime_manifest_checks_versions_and_component_hashes ... ok
test sites::flow_browser::human_verification::tests::manual_handoff_during_shutdown_keeps_the_restore_plan ... ok
test sites::flow_browser::human_verification::tests::regular_content_and_browser_pages_do_not_trigger_a_restart ... ok
test sites::flow_browser::human_verification::tests::security_pages_hand_back_control_on_any_http_site ... ok
test sites::flow_browser::lifecycle::tests::a_new_tab_during_recovery_preserves_existing_pages_and_selected_profile ... ok
test sites::flow_browser::lifecycle::tests::an_inactive_workspace_cannot_expose_its_native_child ... ok
test sites::flow_browser::lifecycle::tests::an_overlay_keeps_the_pending_browser_start_current ... ok
test sites::flow_browser::lifecycle::tests::selecting_a_cached_tab_reopens_all_urls_in_their_original_profiles ... ok
test sites::flow_browser::local_surface::lifecycle_tests::cancelled_startup_finishes_without_consuming_the_exit_signal_twice ... ok
test sites::flow_browser::local_surface::lifecycle_tests::closing_an_unused_surface_does_not_wait_for_a_nonexistent_process ... ok
test sites::flow_browser::local_surface::lifecycle_tests::profile_lock_timeout_does_not_acquire_after_its_deadline ... ok
test sites::flow_browser::local_surface::lifecycle_tests::requested_close_does_not_turn_into_a_crash_or_restart_block ... ok
test sites::flow_browser::local_surface::lifecycle_tests::unexpected_exit_stays_failed_across_frame_polls_until_explicit_teardown ... ok
test sites::flow_browser::media_import::tests::declared_content_length_is_case_insensitive_and_ignored_for_encoded_bodies ... ok
test sites::flow_browser::media_import::tests::durable_receipt_is_atomically_replaced_when_an_operation_is_reverified ... ok
test sites::flow_browser::media_import::tests::flow_image_staging_publishes_hash_named_asset_in_hub ... ok
test sites::flow_browser::media_import::tests::isolated_synthetic_import_is_project_scoped_durable_and_idempotent ... ignored, fixture locale isolée : fournir TRACK_CONTENT_DESKTOP_DATA_DIR et LOCALAPPDATA sous work/
test sites::flow_browser::media_import::tests::page_stream_close_failure_after_staging_keeps_the_imported_artifact_successful ... ok
test sites::flow_browser::media_import::tests::page_stream_close_failures_keep_stage_errors_and_record_cleanup_warnings ... ok
test sites::flow_browser::media_import::tests::rejected_non_media_does_not_consume_batch_bytes_before_the_next_valid_media ... ok
test sites::flow_browser::media_import::tests::staging_rejects_a_body_shorter_than_its_reliable_http_length ... ok
test sites::flow_browser::media_import::tests::supported_images_must_decode_completely_before_they_are_verified ... ok
test sites::flow_browser::media_import::tests::verification_checks_presence_size_hash_and_project_reference ... ok
test sites::flow_browser::native_downloads::tests::delayed_download_events_keep_the_project_selected_when_cef_started_them ... ok
test sites::flow_browser::native_downloads::tests::destination_prompt_is_emitted_once_per_receipt ... ok
test sites::flow_browser::native_downloads::tests::download_event_backlog_is_not_dropped_at_the_old_queue_limit ... ok
test sites::flow_browser::native_downloads::tests::exhausted_import_retries_offer_manual_retry_using_kept_receipt ... ok
test sites::flow_browser::native_downloads::tests::explicit_same_id_choice_survives_generation_reset_after_restart ... ok
test sites::flow_browser::native_downloads::tests::failed_receipt_write_does_not_bind_project_in_memory ... ok
test sites::flow_browser::native_downloads::tests::failed_transfer_receipt_is_never_promoted_to_importable ... ok
test sites::flow_browser::native_downloads::tests::manual_filename_accepts_supported_media_downloads ... ok
test sites::flow_browser::native_downloads::tests::older_download_receipts_default_to_a_fresh_import_retry_budget ... ok
test sites::flow_browser::native_downloads::tests::pending_context_updates_coalesce_without_dropping_download_events ... ok
test sites::flow_browser::native_downloads::tests::project_active_at_download_start_remains_the_frozen_destination ... ok
test sites::flow_browser::native_downloads::tests::restored_project_without_explicit_choice_stays_unbound ... ok
test sites::flow_browser::native_downloads::tests::unresolved_download_tracks_the_latest_project_choice ... ok
test sites::flow_browser::page_recovery::tests::a_missing_cached_profile_refuses_recovery_without_replacing_it ... ok
test sites::flow_browser::page_recovery::tests::opening_in_a_profile_during_recovery_keeps_cached_and_queued_tabs ... ok
test sites::flow_browser::page_recovery::tests::switching_to_an_empty_profile_after_exit_keeps_other_profiles_tabs ... ok
test sites::flow_browser::presentation::tests::hidden_acknowledgement_of_a_visible_viewport_is_reasserted ... ok
test sites::flow_browser::presentation::tests::intentional_masks_and_hidden_or_minimized_parents_stay_hidden ... ok
test sites::flow_browser::presentation::tests::native_errors_are_not_cleared_by_retries ... ok
test sites::flow_browser::presentation::tests::preparing_indicator_has_a_five_second_deadline ... ok
test sites::flow_browser::presentation::tests::preparing_or_visible_acknowledgements_do_not_retry ... ok
test sites::flow_browser::presentation::tests::preparing_phase_polls_at_sparse_cadence_until_window_expires ... ok
test sites::flow_browser::presentation::tests::presentation_error_notification_is_one_shot_and_leaves_the_error_available ... ok
test sites::flow_browser::presentation::tests::requests_are_rate_limited ... ok
test sites::flow_browser::profile_recovery::tests::a_parent_that_returns_during_graceful_wait_prevents_termination ... ok
test sites::flow_browser::profile_recovery::tests::active_parent_or_cancellation_never_terminates ... ok
test sites::flow_browser::profile_recovery::tests::an_already_exited_helper_is_not_reported_as_terminated ... ok
test sites::flow_browser::profile_recovery::tests::cancellation_is_rechecked_before_the_termination_operation ... ok
test sites::flow_browser::profile_recovery::tests::graceful_close_recovers_orphan_without_termination ... ok
test sites::flow_browser::profile_recovery::tests::legacy_parent_pid_reuse_after_the_helper_birth_is_not_live ... ok
test sites::flow_browser::profile_recovery::tests::only_verified_orphan_after_graceful_timeout_is_terminated ... ok
test sites::flow_browser::profile_recovery::tests::parent_verification_error_never_reaches_termination ... ok
test sites::flow_browser::profile_recovery::tests::saved_parent_identity_is_checked_without_an_hwnd ... ok
test sites::flow_browser::session_record_schema_tests::legacy_schema_3_and_4_records_remain_readable_without_parent_identity ... ok
test sites::flow_browser::session_record_schema_tests::schema_5_requires_and_reads_the_parent_process_identity ... ok
test sites::flow_browser::session_worker::profile_lock_tests::cancels_profile_lock_wait_without_relaunching ... ok
test sites::flow_browser::session_worker::profile_lock_tests::lock_wait_timeout_is_bounded ... ok
test sites::flow_browser::session_worker::profile_lock_tests::waits_for_owner_to_release_the_profile_lock ... ok
test sites::flow_browser::tests::a_new_url_after_failed_startup_starts_a_new_single_page_plan ... ok
test sites::flow_browser::tests::active_browser_restore_restarts_after_reading_the_saved_tabs ... ok
test sites::flow_browser::tests::an_empty_browser_destination_opens_the_native_bookmark_manager ... ok
test sites::flow_browser::tests::blank_open_can_request_saved_tab_restoration ... ok
test sites::flow_browser::tests::chromium_startup_retry_is_limited_to_one_attempt ... ok
test sites::flow_browser::tests::disabling_restore_before_catalog_load_does_not_queue_snapshot_deletion ... ok
test sites::flow_browser::tests::explicit_navigation_during_background_restore_waits_without_restart ... ok
test sites::flow_browser::tests::explicit_url_does_not_override_or_consume_pending_snapshot_restore ... ok
test sites::flow_browser::tests::failed_snapshot_load_preserves_the_file_and_unblocks_requested_url ... ok
test sites::flow_browser::tests::flow_import_requires_a_verified_context_for_the_active_project ... ok
test sites::flow_browser::tests::flow_project_results_are_scoped_to_project_and_generation ... ok
test sites::flow_browser::tests::manual_browser_retry_is_only_offered_after_automatic_startup_retry_fails ... ok
test sites::flow_browser::tests::manual_retry_preserves_five_pending_tabs_and_the_active_index_after_startup_failure ... ok
test sites::flow_browser::tests::mode_change_during_snapshot_load_requeues_restore_for_new_generation ... ok
test sites::flow_browser::tests::mode_change_during_startup_preserves_restored_tabs_until_cef_reports_pages ... ok
test sites::flow_browser::tests::session_start_is_adopted_only_for_the_current_visible_request ... ok
test sites::flow_browser::tests::unrelated_browser_internal_pages_remain_blocked ... ok
test sites::flow_browser::windows::process_open_tests::access_denied_is_not_mistaken_for_a_dead_process_even_with_profile_lock ... ok
test sites::flow_browser::windows::process_open_tests::cancellation_stops_identity_retries_before_another_read ... ok
test sites::flow_browser::windows::process_open_tests::exhausted_access_denied_never_becomes_an_exited_process_result ... ok
test sites::flow_browser::windows::process_open_tests::only_access_denied_is_retryable ... ok
test sites::flow_browser::windows::process_open_tests::retries_access_denied_and_accepts_a_later_verified_identity ... ok
test sites::jobs_poll::tests::completed_worker_publishes_its_result ... ok
test sites::jobs_poll::tests::polling_a_blocked_worker_returns_without_waiting ... ok
test sites::tests::a_queued_site_job_can_be_claimed_only_once_across_connections ... ok
test sites::tests::browser_entry_starts_the_session_only_when_the_screen_is_entered ... ok
test sites::tests::changing_sites_project_invalidates_other_jobs_and_same_project_refresh_keeps_cache ... ok
test sites::tests::completed_pixabay_searches_are_reused_for_24_hours_by_exact_request_scope ... ok
test sites::tests::download_hosts_are_allowlisted_and_https_only ... ok
test sites::tests::failed_download_read_keeps_the_io_cause_and_removes_its_partial_file ... ok
test sites::tests::integrated_navigation_allows_web_domains_and_rejects_unsafe_schemes ... ok
test sites::tests::interrupted_partial_download_removes_the_staging_file ... ok
test sites::tests::interrupted_safe_jobs_requeue_but_cancelled_and_uncertain_jobs_do_not_resubmit ... ok
test sites::tests::media_preflight_accepts_active_canonical_registry_projects ... ok
test sites::tests::normalize_pixabay_and_pexels_extract_titles_tags_and_image_thumbnails ... ok
test sites::tests::pause_resume_cancel_and_project_isolation_are_enforced ... ok
test sites::tests::provider_media_names_and_categories_follow_the_hub_contract ... ok
test sites::tests::recovered_flow_poll_error_clears_only_its_own_visible_message ... ok
test sites::tests::recovery_reuses_a_hash_checked_final_file_and_removes_crash_partials ... ok
test sites::tests::request_id_is_idempotent_and_cannot_be_reused_with_other_parameters ... ok
test sites::tests::search_requests_are_versioned_bounded_and_closed_to_unknown_fields ... ok
test sites::tests::secondary_error_details_are_appended_without_replacing_the_primary_failure ... ok
test sites::tests::site_job_failure_codes_preserve_known_prefixes_and_fallback ... ok
test sites::tests::site_job_row_keeps_a_sql_null_as_missing_outputs ... ok
test sites::tests::site_job_row_parses_valid_outputs_json ... ok
test sites::tests::site_job_row_reports_corrupt_outputs_as_a_conversion_error ... ok
test sites::tests::sites_does_not_claim_another_job_until_failed_status_is_persisted ... ok
test sites::tests::sites_poll_results_are_scoped_to_project_and_generation ... ok
test sites::tests::stale_search_cache_without_normalizer_version_is_refreshed ... ok
test sites::tests::supervisor_failure_is_confirmed_only_for_the_same_durable_failure ... ok
test sites::tests::supervisor_zero_row_update_distinguishes_transition_missing_and_uncertain ... ok
test sites::tests::unverified_generation_requests_parse_but_remain_unavailable ... ok
test sites::tests::webview_runtime_probe_reports_status_without_offer_to_download ... ok
test speech::tests::analysis_import_preserves_the_selected_capcut_source_and_settings ... ok
test speech::tests::imports_analysis_envelope_and_preserves_reviewable_fields ... ok
test speech::tests::preflight_rejects_overlapping_ranges_and_bad_confidence ... ok
test speech::tests::report_never_claims_it_changed_capcut ... ok
test speech::tests::separation_plan_requires_visual_context_only_for_removed_segments ... ok
test speech::tests::source_hash_mismatch_blocks_review_export ... ok
test storage::browser_media::tests::browser_media_tables_are_added_when_reopening_schema_v7 ... ok
test storage::browser_media::tests::browser_reverify_updates_legacy_operations_without_revision_or_capcut_checks ... ok
test storage::browser_media::tests::registry_only_browser_import_is_idempotent_and_operation_updates_keep_artifacts ... ok
test storage::maintenance::tests::compact_dry_run_never_mutates_and_apply_preserves_current_revision ... ok
test storage::maintenance::tests::compact_respects_browser_storage_opt_in_and_retention_rules ... ok
test storage::maintenance::tests::compact_with_vacuum_creates_wal_backup_reclaims_disk_space_and_passes_integrity_check ... ok
test storage::maintenance::tests::runtime_pragmas_enable_wal_normal_sync_cache_and_incremental_auto_vacuum ... ok
test storage::maintenance::tests::storage_stats_reports_pages_freelist_and_table_payload_bytes ... ok
test storage::project_revisions::tests::active_project_with_missing_current_revision_is_distinct_from_absent_or_archived ... ok
test storage::project_revisions::tests::comparison_revision_and_operation_are_saved_atomically_for_the_matching_tool ... ok
test storage::tests::capcut_copy_link_and_human_decision_are_atomic_and_keep_one_to_one_titles ... ok
test storage::tests::copies_prototype_database_to_desktop_and_keeps_source ... ok
test storage::tests::design_frame_duration_migration_preserves_legacy_rows_as_unassigned ... ok
test storage::tests::invalid_desktop_database_does_not_silently_fall_back_to_prototype ... ok
test storage::tests::keeps_the_current_database_and_does_not_touch_legacy_sources ... ok
test storage::tests::lists_operations_and_artifacts_by_project_with_structured_json ... ok
test storage::tests::local_media_probe_cache_hits_only_the_same_size_and_modification_key ... ok
test storage::tests::local_media_probe_cache_migration_creates_table_and_preserves_existing_rows ... ok
test storage::tests::local_quiz_test_project_stays_blocked_and_unverified_in_the_cache ... ok
test storage::tests::migrates_local_app_data_prototype_to_an_injected_profile_root ... ok
test storage::tests::migration_keeps_primary_error_and_reports_failed_temporary_cleanup ... ok
test storage::tests::missing_temporary_file_counts_as_successful_cleanup ... ok
test storage::tests::native_project_creation_links_capcut_atomically_and_resumes_without_replacing_revision ... ok
test storage::tests::opening_database_rejects_a_future_schema_without_mutating_it ... ok
test storage::tests::prefers_the_existing_desktop_database_over_the_older_prototype ... ok
test storage::tests::project_bound_plans_migrate_without_guessing_legacy_project_ids ... ok
test storage::tests::project_media_edits_create_immutable_revisions_and_reject_stale_saves ... ok
test storage::tests::quiz_fixture_project_record_keeps_the_canonical_title ... ok
test storage::tests::recovery_fails_closed_for_a_running_run_without_worker_pid ... ok
test storage::tests::recovery_leaves_a_run_untouched_when_process_state_is_unknown ... ok
test storage::tests::registry_only_site_results_are_saved_in_the_durable_job_receipt ... ok
test storage::tests::revision_guard_rejects_stale_result_before_writing_any_rows ... ok
test storage::tests::saves_multiple_outputs_atomically_with_their_operation ... ok
test storage::tests::saves_operation_and_artifact_as_one_project_scoped_transaction ... ok
test storage::tests::saves_project_artifacts_idempotently_and_refuses_content_replacement ... ok
test storage::tests::studio_script_visual_agent_imports_migration_creates_table_and_index ... ok
test storage::tests::successful_migration_reports_when_temporary_cleanup_fails ... ok
test storage::tests::windows_process_open_errors_fail_closed_except_for_missing_pids ... ok
test storage::tests::windows_process_probe_distinguishes_running_and_missing_pids ... ok
test storage::tests::windows_process_wait_reports_active_finished_and_unknown_states ... ok
test system_command::tests::background_command_hides_console_for_a_console_child ... ok
test terminal::layout_tests::new_terminal_sessions_keep_the_default_shell ... ok
test terminal::managed_process_handle_tests::stop_reports_a_closed_channel ... ok
test terminal::managed_process_handle_tests::stop_sends_the_stop_message ... ok
test tool_catalog::tests::catalog_covers_current_native_tools_and_reference_pages ... ok
test tool_catalog::tests::module_action_shortcuts_only_reference_registered_script_ids ... ok
test tool_catalog::tests::native_commands_are_closed_and_scoped_to_catalogued_modules ... ok
test tool_catalog::tests::partial_module_status_matches_connected_desktop_adapters ... ok
test tool_catalog::tests::shared_search_covers_modules_settings_actions_and_engines ... ok
test tool_catalog::tests::shared_search_handles_empty_reference_pages ... ok
test tool_catalog::tests::unbound_or_destructive_capcut_writers_are_not_advertised_to_native_agents ... ok
test ui_bridge::drive::tests::apply_config_updates_maps_all_fields_and_clamps_interval ... ok
test ui_bridge::drive::tests::parse_probe_identity_extracts_email ... ok
test ui_bridge::embedded_ui::tests::embedded_index_html_is_non_empty_and_all_referenced_assets_exist ... ok
test ui_bridge::embedded_ui::tests::embedded_ui_rejects_traversal_and_handles_leading_slash ... ok
test ui_bridge::handlers::projects_handlers::tests::update_info_md_archived_status_replaces_only_status_line ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_defaults_to_bottom_studio_with_badges ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_falls_back_to_first_visible_drawer_when_active_is_hidden ... ok
test ui_bridge::handlers::shell_handlers::activity_bar_tests::activity_bar_rejects_invalid_values_and_keeps_one_visible_drawer ... ok
test ui_bridge::inspect::tests::inspect_has_zero_side_effects_on_script_bridge_and_visuals ... ok
test ui_bridge::inspect::tests::inspect_rejects_invalid_depth_and_unknown_domain ... ok
test ui_bridge::inspect::tests::inspect_summary_and_full_validate_against_desktop_inspect_v1_schema ... ok
test ui_bridge::inspect::tests::render_controller_cached_status_and_subrender_are_non_blocking ... ok
test ui_bridge::inspect::tests::settings_show_returns_structured_preferences ... ok
test ui_bridge::inspect::tests::silence_manager_latest_summary_returns_idle_without_jobs ... ok
test ui_bridge::inspect::tests::ui_state_sync_feeds_desktop_inspect_and_live_snapshot ... ok
test ui_bridge::parity_contract_tests::tests::handlers_has_no_trivial_ok_true_stubs ... ok
test ui_bridge::parity_contract_tests::tests::modularized_ui_bridge_and_ui_v2_submodules_remain_present ... ok
test ui_bridge::parity_contract_tests::tests::ui_v2_screens_and_studio_views_exist_in_catalog ... ok
test ui_bridge::production::tests::compute_blockers_enforces_project_brief_and_required_inputs ... ok
test ui_bridge::production::tests::decide_review_rejects_empty_note_on_refusal ... ok
test ui_bridge::production::tests::loads_all_nine_recipes_with_labels ... ok
test ui_bridge::scripts::tests::collects_and_deduplicates_artifact_paths ... ok
test ui_bridge::scripts::tests::resolves_scope_project_id_correctly ... ok
test ui_bridge::studio_audio::tests::ducking_edits_target_music_and_list_voice_clips ... ok
test ui_bridge::studio_audio::tests::ducking_is_inactive_without_voice_clip ... ok
test ui_bridge::studio_audio::tests::kind_parser_accepts_ui_aliases ... ok
test ui_bridge::studio_comparison::tests::rejects_missing_montage_png ... ok
test ui_bridge::studio_comparison::tests::serializes_reference_candidate_origin ... ok
test ui_bridge::studio_comparison::tests::validates_example_slot_bounds ... ok
test ui_bridge::studio_data::tests::resolve_insert_track_id_creates_new_track_even_when_existing_is_free ... ok
test ui_bridge::studio_data::tests::resolve_insert_track_id_respects_max_composition_tracks ... ok
test ui_bridge::studio_motion_ops::tests::add_graphic_with_vector_rig_validates_and_persists ... ok
test ui_bridge::studio_motion_ops::tests::align_clips_centers_text_and_resets_video_position_keyframe ... ok
test ui_bridge::studio_motion_ops::tests::apply_camera_25d_generates_parallax_keyframes_proportional_to_depth ... ok
test ui_bridge::studio_motion_ops::tests::apply_motion_scene_json_rejects_invalid_schema_or_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::apply_motion_scene_json_updates_existing_graphic_in_snake_case_and_creates_without_clip_id ... ok
test ui_bridge::studio_motion_ops::tests::bake_audio_reactive_generates_smoothed_clamped_keyframes_from_peak_profile ... ok
test ui_bridge::studio_motion_ops::tests::bake_audio_reactive_supports_scale_xy_and_rejects_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_moves_and_eases_multiple_keys_atomically ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_rejects_locked_track ... ok
test ui_bridge::studio_motion_ops::tests::batch_update_keyframes_supports_transform_group_target ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_merges_two_vector_layers_atomically ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_projects_lines_and_paths_preserving_relative_positions ... ok
test ui_bridge::studio_motion_ops::tests::combine_graphics_subtract_builds_compound_evenodd_path ... ok
test ui_bridge::studio_motion_ops::tests::delete_transform_group_removes_group_and_its_keyframes ... ok
test ui_bridge::studio_motion_ops::tests::export_and_apply_motion_scene_json_roundtrips_vectors_masks_groups_and_keyframes ... ok
test ui_bridge::studio_motion_ops::tests::import_svg_graphic_parses_viewbox_paths_and_primitives ... ok
test ui_bridge::studio_motion_ops::tests::import_svg_graphic_rejects_empty_or_invalid_svg ... ok
test ui_bridge::studio_motion_ops::tests::set_clip_mask_adds_updates_and_removes_mask ... ok
test ui_bridge::studio_motion_ops::tests::toggle_template_collapse_flips_is_collapsed_flag ... ok
test ui_bridge::studio_motion_ops::tests::update_graphic_updates_style_and_vector_rig_respecting_lock ... ok
test ui_bridge::studio_motion_ops::tests::upsert_transform_group_creates_reassigns_and_prunes_empty_previous_group ... ok
test ui_bridge::studio_silence::tests::latest_summary_for_project_reads_ready_job_camel_case_fields ... ok
test ui_bridge::studio_silence::tests::reports_ripple_conflicts_from_locked_tracks_and_narrative_sequences ... ok
test ui_bridge::studio_silence::tests::validates_and_applies_multiple_remove_ranges_as_one_timeline_edit ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_commits_and_rolls_back_on_error ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_dry_run_leaves_comp_untouched ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_rejects_duplicate_ref_and_missing_kind ... ok
test ui_bridge::studio_stage_ops::tests::apply_stage_patch_rejects_wrong_schema_version ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_accepts_full_light_payload ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_roundtrip_keeps_world_and_deletes ... ok
test ui_bridge::studio_stage_ops::tests::locked_track_rejects_stage_mutations ... ok
test ui_bridge::studio_stage_ops::tests::set_clip_meta_and_upsert_action_validate ... ok
test ui_bridge::studio_stage_ops::tests::world_apply_same_world_preserves_previous_overrides ... ok
test ui_bridge::studio_text_audio::tests::empty_operation_batch_is_rejected_before_touching_the_store ... ok
test ui_bridge::studio_text_audio::tests::invalid_operation_payload_names_the_rejected_field ... ok
test ui_bridge::studio_text_audio::tests::projection_serializes_segment_kinds ... ok
test ui_bridge::studio_text_audio::tests::render_engine_parser_accepts_known_ids_only ... ok
test ui_bridge::studio_text_audio::tests::state_exposes_catalog_engines_and_cost_profiles ... ok
test ui_bridge::studio_text_audio::tests::timeline_rows_only_keep_tracks_with_text_or_audio ... ok
test ui_bridge::studio_timeline_ops::tests::delete_left_side_splits_and_ripples_main_track ... ok
test ui_bridge::studio_timeline_ops::tests::delete_right_side_keeps_prefix ... ok
test ui_bridge::studio_timeline_ops::tests::duplicate_single_clip_appends_contiguous_copy ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_auto_stacks_when_target_track_overlaps ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_compacts_main_track_when_magnet_enabled ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_insert_track_at_index_zero_creates_top_track ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_insert_track_at_index_zero_with_magnet_preserves_start_time ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_moves_linked_group_atomically ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_overlapping_visual_track_stacks_above_instead_of_origin ... ok
test ui_bridge::studio_timeline_ops::tests::move_clips_text_dropped_on_audio_track_zero_auto_stacks_above_never_bounces_back ... ok
test ui_bridge::studio_timeline_ops::tests::parse_share_targets_parses_ranges_and_clips ... ok
test ui_bridge::studio_timeline_ops::tests::paste_track_duplicates_at_playhead_and_merges ... ok
test ui_bridge::studio_timeline_ops::tests::reset_transformations_succeeds_on_image_clip_and_clears_all_keyframes ... ok
test ui_bridge::studio_timeline_ops::tests::set_keyframes_batch_accepts_snake_case_and_replaces_existing_frame ... ok
test ui_bridge::studio_timeline_ops::tests::set_keyframes_batch_updates_multiple_properties_atomically ... ok
test ui_bridge::studio_video_review::tests::export_file_names_strip_reserved_characters ... ok
test ui_bridge::tests::desktop_inspect_rpc_returns_structured_host_state ... ok
test ui_bridge::tests::embedded_bridge_server_serves_health_and_rejects_unauthenticated_media ... ok
test ui_bridge::tests::embedded_ui_http_serves_index_and_referenced_javascript_with_cache_headers ... ok
test ui_bridge::tests::internal_notify_rejects_missing_token_and_broadcasts_valid_event ... ok
test ui_bridge::tests::media_range_parser_and_percent_decoder_handle_edge_cases ... ok
test ui_bridge::tests::open_media_file_rejects_paths_outside_allowed_roots ... ok
test ui_bridge::tests::rpc_dispatcher_handles_navigation_window_and_diagnostics ... ok
test ui_bridge::tests::sanitize_drop_filename_strips_traversal_and_unsafe_chars ... ok
test ui_bridge::tests::studio_assets_catalogs_and_presets_are_exposed_cleanly ... ok
test ui_bridge::tests::window_command_parses_known_actions_and_rejects_unknown ... ok
test ui_v2::agent_live::tests::agent_live_fast_tick_only_tracks_pending_work ... ok
test ui_v2::agent_live::tests::destination_and_studio_view_mapping_covers_all_canonical_aliases ... ok
test ui_v2::agent_live::tests::live_state_snapshot_satisfies_agent_control_contract ... ok
test ui_v2::agent_live::tests::navigate_and_message_commands_emit_push_events_and_complete ... ok
test ui_v2::agent_live::tests::shell_preferences_maps_to_settings_and_layout_rpcs ... ok
test ui_v2::agent_live_osr::tests::agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict ... ok
test ui_v2::agent_live_studio::tests::agent_live_ack_resolves_deferred_request ... ok
test ui_v2::agent_live_studio::tests::agent_live_browser_commands_use_exact_open_url_and_session_order ... ok
test ui_v2::agent_live_studio::tests::agent_live_shell_preferences_persists_compact_layout ... ok
test ui_v2::agent_live_studio::tests::agent_live_studio_render_and_silence_controls_enforce_revision_and_human_gates ... ok
test ui_v2::agent_live_studio::tests::agent_live_studio_skills_hard_delete_requires_confirm_true ... ok
test ui_v2::cef_compositor::tests::async_window_op_throttle_prevents_83hz_cross_process_flood ... ok
test ui_v2::cef_compositor::tests::clamp_cutout_clips_partial_overlap_and_rejects_empty ... ok
test ui_v2::cef_compositor::tests::foreign_zorder_is_always_async ... ok
test ui_v2::cef_compositor::tests::host_slot_target_hides_all_foreign_cef_siblings ... ok
test ui_v2::cef_compositor::tests::inactive_cef_sibling_above_webview_is_demoted_but_target_and_host_are_kept ... ok
test ui_v2::cef_compositor::tests::unauthorized_foreign_cef_siblings_are_hidden_strictly_by_surface_mode ... ok
test ui_v2::native_audio_host::tests::native_audio_host_updates_monitor_and_reports_honest_meter_when_idle ... ok
test ui_v2::tests::bridge_commands_trigger_host_wakeup_immediately ... ok
test ui_v2::tests::browser_viewport_mode_is_strictly_scoped_across_all_screens ... ok
test ui_v2::tests::host_repaint_interval_drops_to_idle_when_no_cef_or_audio_active ... ok
test ui_v2::tests::host_repaint_interval_stays_60hz_when_cef_or_audio_active ... ok
test ui_v2::window_drag::tests::compute_restored_drag_origin_keeps_cursor_proportional ... ok
test ui_v2::window_drag::tests::compute_titlebar_anchor_y_clamps_for_any_dpi ... ok
test ui_v2::window_drag::tests::pack_screen_lparam_preserves_negative_monitor_coordinates ... ok
test webview_host::tests::activating_an_unprepared_cef_surface_preserves_the_current_surface ... ok
test worker::tests::bounded_reader_preserves_eof_and_truncation_behavior ... ok
test worker::tests::bounded_reader_propagates_read_errors_after_partial_data ... ok
test worker::tests::ffprobe_cleanup_diagnostics_are_appended_to_the_primary_error ... ok
test worker::tests::inherited_lease_reports_io_path_and_cause_after_the_wait_window ... ok
test worker::tests::inherited_lease_reports_json_path_and_decode_cause_after_the_wait_window ... ok
test worker::tests::inherited_lease_waits_for_a_missing_record_then_accepts_the_expected_worker ... ok
test worker::tests::inherited_lease_without_the_expected_pid_remains_fail_closed ... ok
test worker::tests::locates_a_packaged_install_without_a_cargo_target_directory ... ok
test worker::tests::media_command_cancellation_kills_and_reaps_the_child ... ok
test worker::tests::media_command_output_cap_stops_a_noisy_child ... ok
test worker::tests::media_command_test_child ... ok
test worker::tests::media_command_timeout_kills_and_reaps_the_child ... ok
test worker::tests::media_inspection_reports_missing_and_non_file_inputs ... ok
test worker::tests::media_inspection_user_message_includes_category_and_cause ... ok
test worker::tests::parses_common_video_frame_rates_without_accepting_invalid_values ... ok
test worker::tests::release_worker_requires_bundled_node_while_development_can_use_path ... ok
test worker::tests::worker_uses_the_same_scheduler_root_as_node_in_a_user_install ... ok

test result: ok. 1367 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 198.19s

     Running tests\no_unprotected_commands.rs (native\track-content-desktop\target\debug\deps\no_unprotected_commands-4eec57c7217e02e1.exe)

running 7 tests
test all_process_commands_must_use_background_or_explicit_gui_creation ... ok
test scanner_allows_only_explicit_gui_executables ... ok
test scanner_rejects_constructor_macros_using_type_metavariables ... ok
test scanner_rejects_manual_windows_creation_flags ... ok
test scanner_rejects_ufcs_command_constructors_and_flags_inside_macros ... ok
test scanner_rejects_ufcs_function_pointers_and_macro_constructors ... ok
test scanner_rejects_unlisted_and_aliased_command_constructors ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 18.08s
EXIT_CODE=0
```

### 4a. Invoke-MaintenanceGate.ps1

```text
=== Track Content Desktop - Unified Verification Gate ===
Repo root : C:\Users\kevin\Allproject\track_content
Cargo.toml: C:\Users\kevin\Allproject\track_content\native\track-content-desktop\Cargo.toml
Cargo jobs: 2 (-Jobs parameter)

[PASS] 1. Workspace Hygiene -- No residual artifacts or non-ASCII .ps1 issues. (4,3s)
[PASS] 2. Modularity Budget -- Rust >200KB: 0 | Rust 100-200KB: 15 | UI v2 >45KB: 0 (0,3s)
Running cargo clippy --bins --tests --jobs 2 -- -D warnings...
[PASS] 3. Cargo Check -- 0 compile errors (--bins --tests), proven by the clippy pass. (0,0s)
[PASS] 4. Cargo Clippy (-D warnings) -- 0 Clippy warnings/errors (--bins --tests). (3,8s)
Running cargo test...
[PASS] 5. Cargo Test -- test result: ok. 1367 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 182.95s | test result: ok. 1367 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 186.94s | test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.89s (390,2s)
Running pnpm check & pnpm build...
[PASS] 6. UI v2 (pnpm check & build) -- 0 svelte-check errors, dist built (entry: 228,2 KB, largest: 228,2 KB, total: 1730,5 KB, 79 assets). (96,8s)

Report written to: C:\Users\kevin\Allproject\track_content\native\track-content-desktop\docs\maintenance-gate-report.md
Mirrored report to Drive bridge: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md
EXIT_CODE=0
```

### 4b. Capture-PerfBaseline.ps1

```text
Performance baseline saved: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json
EXIT_CODE=0
```

### JSON baseline exact

```json
{
  "schemaVersion": 1,
  "capturedAt": "2026-12-11T09:51:51+01:00",
  "durationSec": 6.53,
  "machine": {
    "logicalProcessors": 8,
    "totalRamMb": 32486.91,
    "availableRamMb": 16782.63
  },
  "appRunning": false,
  "sampleCount": 3,
  "intervalSeconds": 2,
  "processes": {
    "rustHost": {
      "count": 0,
      "workingSetMb": 0.0,
      "privateMb": 0.0,
      "peakWorkingSetMb": 0.0,
      "avgCpuPercent": 0.0
    },
    "webview2": {
      "count": 0,
      "workingSetMb": 0.0,
      "privateMb": 0.0,
      "peakWorkingSetMb": 0.0,
      "avgCpuPercent": 0.0
    },
    "cefBrowser": {
      "count": 0,
      "workingSetMb": 0.0,
      "privateMb": 0.0,
      "peakWorkingSetMb": 0.0,
      "avgCpuPercent": 0.0
    },
    "nodeScripts": {
      "count": 0,
      "workingSetMb": 0.0,
      "privateMb": 0.0,
      "peakWorkingSetMb": 0.0,
      "avgCpuPercent": 0.0
    },
    "other": {
      "count": 0,
      "workingSetMb": 0.0,
      "privateMb": 0.0,
      "peakWorkingSetMb": 0.0,
      "avgCpuPercent": 0.0
    },
    "total": {
      "count": 0,
      "workingSetMb": 0.0,
      "privateMb": 0.0,
      "peakWorkingSetMb": 0.0,
      "avgCpuPercent": 0.0
    }
  },
  "sampleErrors": [],
  "artifacts": {
    "uiDistIndexKb": 0.52,
    "uiDistEntryJsKb": 228.21,
    "uiDistLargestChunkKb": 228.21,
    "uiDistTotalKb": 1730.53,
    "uiDistChunkCount": 79,
    "uiSourceTop12": [
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts",
        "sizeBytes": 44995,
        "sizeKb": 43.94
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte",
        "sizeBytes": 44176,
        "sizeKb": 43.14
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte",
        "sizeBytes": 42298,
        "sizeKb": 41.31
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte",
        "sizeBytes": 40090,
        "sizeKb": 39.15
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte",
        "sizeBytes": 38264,
        "sizeKb": 37.37
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/styles/shell.css",
        "sizeBytes": 37360,
        "sizeKb": 36.48
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/lib/videoReviewStore.svelte.ts",
        "sizeBytes": 37106,
        "sizeKb": 36.24
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte",
        "sizeBytes": 35357,
        "sizeKb": 34.53
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts",
        "sizeBytes": 32135,
        "sizeKb": 31.38
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts",
        "sizeBytes": 31917,
        "sizeKb": 31.17
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts",
        "sizeBytes": 31358,
        "sizeKb": 30.62
      },
      {
        "path": "native/track-content-desktop/resources/ui-v2/src/lib/types.ts",
        "sizeBytes": 30895,
        "sizeKb": 30.17
      }
    ],
    "rustSourceTop12": [
      {
        "path": "native/track-content-desktop/src/storage.rs",
        "sizeBytes": 203436,
        "sizeKb": 198.67
      },
      {
        "path": "native/track-content-desktop/src/dossiers.rs",
        "sizeBytes": 182164,
        "sizeKb": 177.89
      },
      {
        "path": "native/track-content-desktop/src/editing_studio/text_audio.rs",
        "sizeBytes": 173863,
        "sizeKb": 169.79
      },
      {
        "path": "native/track-content-desktop/src/editing_studio/composition.rs",
        "sizeBytes": 152056,
        "sizeKb": 148.49
      },
      {
        "path": "native/track-content-desktop/src/editing_studio/timeline_edit.rs",
        "sizeBytes": 136808,
        "sizeKb": 133.6
      },
      {
        "path": "native/track-content-desktop/src/editing_studio/timeline_edit/tests.rs",
        "sizeBytes": 126557,
        "sizeKb": 123.59
      },
      {
        "path": "native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs",
        "sizeBytes": 123354,
        "sizeKb": 120.46
      },
      {
        "path": "native/track-content-desktop/src/editing_studio/design.rs",
        "sizeBytes": 121409,
        "sizeKb": 118.56
      },
      {
        "path": "native/track-content-desktop/src/sites/flow_browser.rs",
        "sizeBytes": 120975,
        "sizeKb": 118.14
      },
      {
        "path": "native/track-content-desktop/src/editing_studio/workspace/composition_editor/tests.rs",
        "sizeBytes": 118948,
        "sizeKb": 116.16
      },
      {
        "path": "native/track-content-desktop/src/agent_runtime/contract.rs",
        "sizeBytes": 113364,
        "sizeKb": 110.71
      },
      {
        "path": "native/track-content-desktop/src/agent_cli/editing_studio/script_visuals.rs",
        "sizeBytes": 112372,
        "sizeKb": 109.74
      }
    ],
    "debugExeKb": 64365.0,
    "releaseExeKb": 43838.5,
    "sqliteDbKb": 1096288.0
  },
  "qualityGate": {
    "durationSec": null,
    "cargoClippySec": null,
    "cargoTestSec": null,
    "uiBuildSec": null
  },
  "cliInspect": null
}
```
