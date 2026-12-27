# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-27 05:33:58
- **Duration :** 865.7s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **FAIL** (FAIL: 1, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 7.6s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.6s | Rust >200KB: 0 \| Rust 100-200KB: 16 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 52.1s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **FAIL** | 683.8s | Exit code 101 |
| 6. UI v2 (pnpm check & build) | **PASS** | 121.4s | 0 svelte-check errors, dist built (entry: 87.1 KB (limit 205 KB), largest: 180.9 KB, total: 2870.6 KB, 134 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 16
  - src/dossiers.rs (177.9 KB)
  - src/editing_studio/text_audio.rs (170.1 KB)
  - src/sites/flow_browser.rs (150.2 KB)
  - src/editing_studio/composition.rs (147.7 KB)
  - src/storage/mod.rs (140.7 KB)
  - src/editing_studio/timeline_edit.rs (135.6 KB)
  - src/editing_studio/timeline_edit/tests.rs (123.8 KB)
  - src/editing_studio/motion_craft.rs (122.3 KB)
  - src/ui_bridge/studio_motion_ops.rs (120.6 KB)
  - src/editing_studio/design.rs (118.6 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116.8 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (112.1 KB)
  - src/agent_runtime/contract.rs (109.9 KB)
  - src/editing_studio/template_macro.rs (109.8 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109.4 KB)
  - src/ui_bridge/studio_timeline_ops.rs (100.4 KB)
UI v2 src/ > 45 KB: 0
```

## Details: 5. Cargo Test

```text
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
test ui_bridge::studio_stage_compose::tests::compose_shot_commits_and_rolls_back_on_error ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_dry_run_leaves_comp_untouched ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_rejects_duplicate_ref_and_missing_kind ... ok
test ui_bridge::studio_stage_ops::tests::apply_stage_patch_rejects_wrong_schema_version ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_accepts_full_light_payload ... ok
test ui_bridge::studio_stage_ops::tests::light_upsert_roundtrip_keeps_world_and_deletes ... ok
test ui_bridge::studio_stage_ops::tests::locked_track_rejects_stage_mutations ... ok
test ui_bridge::studio_stage_ops::tests::set_clip_meta_and_upsert_action_validate ... ok
test ui_bridge::studio_stage_ops::tests::world_apply_same_world_preserves_previous_overrides ... ok
test ui_bridge::studio_voice::tests::session_to_json_reports_real_output_file_existence ... ok
test ui_v2::cef_idle_reaper::tests::an_export_shortens_the_idle_delay_without_enabling_a_disabled_reaper ... ok
test ui_v2::cef_idle_reaper::tests::cef_idle_reaper_disabled_when_timeout_is_none ... ok
test ui_v2::cef_idle_reaper::tests::cef_idle_reaper_transitions_to_sleeping_and_increments_reaped_count ... ok
test ui_v2::cef_idle_reaper::tests::cef_idle_reaper_triggers_after_timeout_and_resets_when_visible_or_busy ... ok
test ui_v2::cef_idle_reaper::tests::controlled_idle_timeout_override_reaps_after_fifteen_seconds ... ok
test workspace_leases::tests_w2::checkpoint_deduplicates_per_lease_and_prunes_beyond_20 ... ok
test workspace_leases::tests_w2::cli_checkpoints_and_check_accept_multi_option_combinations ... ok
test workspace_leases::tests_w2::resolve_cli_owner_prefers_env_override_and_falls_back_cleanly ... ok
test workspace_leases::tests_w2::rollback_checkpoint_requires_confirm_and_blocks_if_timeline_locked ... ok
test workspace_leases::tests_w2::rollback_checkpoint_restores_composition_and_marks_rolled_back ... ok
test workspace_leases::tests_w2::rollback_v1_schema_validates_valid_and_rejects_invalid_payloads ... ok
test workspace_leases::tests_w2::scoped_lease_auto_acquires_heartbeats_and_releases_on_drop ... ok
test workspace_leases::tests_w2::scoped_lease_heartbeat_blank_summary_preserves_existing_task_summary ... ok
test workspace_leases::tests_w2::scoped_lease_reentrant_does_not_release_outer_agent_lease ... ok
test workspace_leases::tests_w2::scoped_lease_respects_human_ui_lock_with_lock_held_by_user ... ok

failures:

---- agent_registry::tests::zero_isolated_tools_contract stdout ----

thread 'agent_registry::tests::zero_isolated_tools_contract' panicked at crates\tc-agent-cli\src\..\..\..\src\agent_registry\tests.rs:792:5:
Unclassified tools: ["tools/channel-niche-manager.mjs"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    agent_registry::tests::zero_isolated_tools_contract

test result: FAILED. 301 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 66.11s

error: test failed, to rerun pass `-p tc-agent-cli --lib`
```
