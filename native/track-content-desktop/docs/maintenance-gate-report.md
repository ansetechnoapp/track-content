# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-24 17:00:51
- **Duration :** 570.6s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 7.2s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.4s | Rust >200KB: 0 \| Rust 100-200KB: 16 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 27.7s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 437.9s | test result: ok. 278 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 14.76s \| test result: ok. 122 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 26.80s \| test result: ok. 1088 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 199.87s \| test result: ok. 355 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 46.74s \| test result: ok. 355 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 37.08s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 21.34s |
| 6. UI v2 (pnpm check & build) | **PASS** | 97.2s | 0 svelte-check errors, dist built (entry: 84.3 KB (limit 205 KB), largest: 169.7 KB, total: 2660 KB, 130 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 16
  - src/dossiers.rs (177.9 KB)
  - src/editing_studio/text_audio.rs (170.1 KB)
  - src/editing_studio/composition.rs (149.9 KB)
  - src/storage/mod.rs (140.7 KB)
  - src/editing_studio/timeline_edit.rs (134.0 KB)
  - src/sites/flow_browser.rs (133.6 KB)
  - src/editing_studio/timeline_edit/tests.rs (123.8 KB)
  - src/ui_bridge/studio_motion_ops.rs (120.6 KB)
  - src/editing_studio/motion_craft.rs (119.9 KB)
  - src/editing_studio/design.rs (118.6 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116.8 KB)
  - src/agent_runtime/contract.rs (112.2 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (112.1 KB)
  - src/editing_studio/template_macro.rs (109.8 KB)
  - src/editing_studio/workspace/composition_render.rs (109.6 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109.6 KB)
UI v2 src/ > 45 KB: 0
```
