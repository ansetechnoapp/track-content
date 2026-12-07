# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-06 09:20:35
- **Duration :** 531.8s
- **Cargo jobs :** 4 (half of 8 logical CPUs (default budget)); targets: --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 6.2s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.2s | Rust >200KB: 0 \| Rust 100-200KB: 36 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (--bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 115.0s | 0 Clippy warnings/errors (--bins --tests). |
| 5. Cargo Test | **PASS** | 355.9s | test result: ok. 1781 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out; finished in 121.35s \| test result: ok. 1781 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out; finished in 112.34s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.02s |
| 6. UI v2 (pnpm check & build) | **PASS** | 54.4s | 0 svelte-check errors, dist/index.html built (1140.7 KB). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 36
  - src/storage.rs (198.9 KB)
  - src/dossiers.rs (178.1 KB)
  - src/app/app_state/studio_ui_states.rs (173.3 KB)
  - src/editing_studio/text_audio.rs (170.4 KB)
  - src/sites/media_helpers.rs (163.6 KB)
  - src/app/editing_studio_composition_ui.rs (163.4 KB)
  - src/editing_studio/native_playback/engine.rs (150.6 KB)
  - src/app/editing_studio_composition_ui/timeline_and_inspector_part2b.rs (150.1 KB)
  - src/app/editing_studio_script_visuals_ui.rs (147.8 KB)
  - src/editing_studio/composition.rs (147.2 KB)
  - src/app/editing_studio_ui.rs (137.5 KB)
  - src/app/editing_studio_text_audio_ui.rs (134.1 KB)
  - src/editing_studio/timeline_edit.rs (133.8 KB)
  - src/app/shell_ui.rs (127.3 KB)
  - src/editing_studio/design.rs (127.2 KB)
  - src/sites/flow_browser.rs (125.8 KB)
  - src/editing_studio/timeline_edit/tests.rs (123.6 KB)
  - src/app/editing_studio_audio_ui/tts_generation.rs (122.1 KB)
  - src/app/motion_support.rs (120.8 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (119.8 KB)
  - src/app/editing_studio_script_visuals_ui/panels_part2.rs (119.5 KB)
  - src/editing_studio/workspace/composition_editor/editor_ops_part3.rs (118.9 KB)
  - src/app/google_drive_ui.rs (115.3 KB)
  - src/editing_studio/workspace/composition_render.rs (115.2 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (114.5 KB)
  - src/app/editing_studio_code_artefacts_ui.rs (113.4 KB)
  - src/app/editing_studio_template_ui.rs (112.1 KB)
  - src/app/capcut_support.rs (111.9 KB)
  - src/app/editing_studio_skills_ui.rs (111.2 KB)
  - src/agent_runtime/contract.rs (110.8 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (110.3 KB)
  - src/editing_studio/workspace/composition_editor.rs (110.2 KB)
  - src/editing_studio/template_macro.rs (108.9 KB)
  - src/editing_studio/workspace/composition_editor/editor_ops_part2.rs (108.1 KB)
  - src/app.rs (106.1 KB)
  - src/app/capcut_motion_templates_ui.rs (104.2 KB)
UI v2 src/ > 45 KB: 0
```
