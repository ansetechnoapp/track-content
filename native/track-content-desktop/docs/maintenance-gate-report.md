# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-21 15:05:05
- **Duration :** 968.9s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 6.9s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.3s | Rust >200KB: 0 \| Rust 100-200KB: 15 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 148.5s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 716.9s | test result: ok. 265 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.68s \| test result: ok. 121 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 48.19s \| test result: ok. 1038 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 183.30s \| test result: ok. 344 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 55.77s \| test result: ok. 344 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 32.25s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.39s |
| 6. UI v2 (pnpm check & build) | **PASS** | 96.1s | 0 svelte-check errors, dist built (entry: 77 KB (limit 205 KB), largest: 156.2 KB, total: 2423.7 KB, 125 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 15
  - src/dossiers.rs (177.9 KB)
  - src/editing_studio/text_audio.rs (170.1 KB)
  - src/editing_studio/composition.rs (149.3 KB)
  - src/storage/mod.rs (143.4 KB)
  - src/editing_studio/timeline_edit.rs (133.6 KB)
  - src/sites/flow_browser.rs (130.1 KB)
  - src/editing_studio/timeline_edit/tests.rs (123.8 KB)
  - src/ui_bridge/studio_motion_ops.rs (120.6 KB)
  - src/editing_studio/design.rs (118.6 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116.8 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (112.1 KB)
  - src/agent_runtime/contract.rs (110.3 KB)
  - src/editing_studio/workspace/composition_render.rs (109.6 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109.6 KB)
  - src/editing_studio/template_macro.rs (109.0 KB)
UI v2 src/ > 45 KB: 0
```
