# LOT-P4 — Rapport d'execution

- **Date :** 2026-12-11
- **Specification :** [LOT-P4-SPEC.md](./LOT-P4-SPEC.md)
- **Resultat :** implementation et toutes les portes obligatoires reussies (code retour 0).

## Changements

- `src/sites/flow_browser/embed.rs` : `configure_ipc_socket` remet la socket acceptee en mode bloquant avant de configurer ses timeouts; la boucle IPC distingue `TimedOut` de `WouldBlock` et temporise defensivement ce dernier. Le test `accepted_ipc_socket_is_blocking_and_respects_read_timeout` verifie une lecture qui attend effectivement.
- `src/ui_v2/mod.rs` : les snapshots Browser et HyperFrames sont limites a 250 ms, avec rafraichissement force lors des transitions d'ecran/projet ou commandes applicables. Le snapshot HyperFrames conserve sa mise a jour conditionnelle. Le test `host_snapshot_refresh_throttles_periodic_ticks_but_allows_forced_updates` couvre intervalle, absence de rafraichissement periodique et force.
- `src/agent_runtime/store.rs` : purge des evenements non-dialogue au-dela de 2 000, des messages au-dela de 500, lancee toutes les 100 insertions. Une erreur transitoire de purge ne fait pas echouer l'insertion.
- `src/agent_runtime/tests.rs` : test `prune_old_events_caps_non_messages_while_preserving_recent_dialogue_messages`, autorise par la specification, verifie la retention manuelle et automatique, la conservation des messages et un curseur recent.
- `packaging/Capture-PerfBaseline.ps1` : les quatre durees acceptent le separateur decimal `.` ou `,` puis sont parsees en culture invariante; l'inspection CLI privilegie le binaire Release lorsqu'il est plus recent et attend jusqu'a 5 secondes dans le budget de capture.

## Porte 1 — garde-fous, tailles, ASCII et AST

Etat du controle final :

```text
src/ui_v2/mod.rs=26494 bytes; limit=26500; pass=True
src/agent_runtime/store.rs=25376 bytes; limit=27000; pass=True
Rust files over 204800 bytes=0
Added #[allow(dead_code)]=0
Capture-PerfBaseline.ps1 non-ASCII bytes=0; AST errors=0
Pre-existing protected paths marked dirty=103 (status unchanged from initial inspection)
Gate 1 PASS
```

Le depot etait deja sale avant cette tache, notamment dans `resources/ui-v2/`, `src/storage.rs`, `scripts/bridge-watch.ps1` et avec des fichiers non suivis proteges. Ces changements preexistants n'ont pas ete inclus dans les changements P4. Le statut des 103 entrees protegees est reste identique apres la porte maintenance; son etape UI a execute le build demande.

## Porte 2 — Clippy strict

Commande :

```powershell
cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
```

Sortie :

```text
   Compiling track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 48s
```

## Porte 3 — tests cibles

### `flow_browser::embed`

Commande :

```powershell
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop flow_browser::embed --jobs 2 -- --test-threads=1
```

Sortie :

```text
   Compiling track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2m 34s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 18 tests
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
test sites::flow_browser::embed::tests::accepted_ipc_socket_is_blocking_and_respects_read_timeout ... ok
test sites::flow_browser::embed::tests::authenticated_hello_requires_matching_schema_token_and_pid ... ok
test sites::flow_browser::embed::tests::close_before_authenticated_hello_waits_for_handshake ... ok
test sites::flow_browser::embed::tests::each_browser_attempt_gets_a_distinct_preserved_log_directory ... ok
test sites::flow_browser::embed::tests::queued_download_events_survive_navigation_event_bursts ... ok
test sites::flow_browser::embed::tests::runtime_manifest_checks_versions_and_component_hashes ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 1355 filtered out; finished in 0.81s
```

### `ui_v2`

Commande :

```powershell
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2 -- --test-threads=1
```

Sortie :

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.04s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 29 tests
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
test ui_v2::tests::host_snapshot_refresh_throttles_periodic_ticks_but_allows_forced_updates ... ok
test ui_v2::window_drag::tests::compute_restored_drag_origin_keeps_cursor_proportional ... ok
test ui_v2::window_drag::tests::compute_titlebar_anchor_y_clamps_for_any_dpi ... ok
test ui_v2::window_drag::tests::pack_screen_lparam_preserves_negative_monitor_coordinates ... ok

test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 1344 filtered out; finished in 1.51s
```

### `agent_runtime`

Commande :

```powershell
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_runtime --jobs 2 -- --test-threads=1
```

Sortie :

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.30s
     Running unittests src\main.rs (native\track-content-desktop\target\debug\deps\track_content_desktop-e6d95a76065bbdf5.exe)

running 51 tests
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
test agent_runtime::tests::prune_old_events_caps_non_messages_while_preserving_recent_dialogue_messages ... ok
test agent_runtime::tests::request_schema_and_serde_agree_on_all_command_variants ... ok
test agent_runtime::tests::studio_panels_rejects_design_and_frame_duplicate_visibility_override ... ok
test agent_runtime::tests::studio_preview_command_allows_an_omitted_range_for_native_auto_selection ... ok
test agent_runtime::tests::studio_preview_command_validates_range_and_target_frames ... ok
test agent_runtime::tests::studio_reveal_accepts_montage_video_view ... ok
test agent_runtime::tests::studio_reveal_accepts_text_audio_workbench_view ... ok
test agent_runtime::tests::studio_reveal_and_panel_commands_cover_every_real_view ... ok
test agent_runtime::tests::timeline_view_command_rejects_invalid_numeric_ranges ... ok
test agent_runtime::tests::unconfirmed_sessions_mark_pending_effects_without_changing_receipt_status ... ok

test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 1322 filtered out; finished in 7.49s
```

### Porte de maintenance unifiee

Commande :

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
```

Sortie :

```text
=== Track Content Desktop - Unified Verification Gate ===
Repo root : C:\Users\kevin\Allproject\track_content
Cargo.toml: C:\Users\kevin\Allproject\track_content\native\track-content-desktop\Cargo.toml
Cargo jobs: 2 (-Jobs parameter)

[PASS] 1. Workspace Hygiene -- No residual artifacts or non-ASCII .ps1 issues. (3,5s)
[PASS] 2. Modularity Budget -- Rust >200KB: 0 | Rust 100-200KB: 15 | UI v2 >45KB: 0 (0,2s)
Running cargo clippy --bins --tests --jobs 2 -- -D warnings...
[PASS] 3. Cargo Check -- 0 compile errors (--bins --tests), proven by the clippy pass. (0,0s)
[PASS] 4. Cargo Clippy (-D warnings) -- 0 Clippy warnings/errors (--bins --tests). (3,2s)
[SKIP] 5. Cargo Test -- Skipped via -SkipTests. (0,0s)
Running pnpm check & pnpm build...
[PASS] 6. UI v2 (pnpm check & build) -- 0 svelte-check errors, dist built (entry: 228,2 KB, largest: 228,2 KB, total: 1730,5 KB, 79 assets). (91,2s)

Report written to: C:\Users\kevin\Allproject\track_content\native\track-content-desktop\docs\maintenance-gate-report.md
Mirrored report to Drive bridge: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md
```

### Capture de performance

Commande :

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2
```

Sortie et verification :

```text
Performance baseline saved: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json
{"durationSec":98.3,"cargoClippySec":3.2,"cargoTestSec":0.0,"uiBuildSec":91.2}
Verified qualityGate fields in G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json
```

Les quatre proprietes `qualityGate` sont numeriques et non nulles. `cargoTestSec` vaut `0.0` car la porte maintenance prescrite a ete lancee avec `-SkipTests`.

## Porte 4 — build binaire

Commande :

```powershell
cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
```

Sortie :

```text
   Compiling track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 55s
```

Le binaire debug `target/debug/track-content-desktop.exe` est present. Aucune mesure live du CPU du processus CEF n'a ete effectuee dans cette validation; la baisse CPU attendue decoule du correctif IPC et n'est pas revendiquee comme une mesure constate.
