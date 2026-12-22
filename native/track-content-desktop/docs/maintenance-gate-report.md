# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-22 11:15:49
- **Duration :** 1069,6s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 4,0s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0,4s | Rust >200KB: 0 \| Rust 100-200KB: 15 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 124,9s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 822,1s | test result: ok. 267 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 26.23s \| test result: ok. 121 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 42.38s \| test result: ok. 1047 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 294.11s \| test result: ok. 344 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 42.73s \| test result: ok. 344 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 36.86s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 30.65s |
| 6. UI v2 (pnpm check & build) | **PASS** | 118,1s | 0 svelte-check errors, dist built (entry: 77 KB (limit 205 KB), largest: 159,2 KB, total: 2457,1 KB, 126 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 15
  - src/dossiers.rs (177,9 KB)
  - src/editing_studio/text_audio.rs (170,1 KB)
  - src/editing_studio/composition.rs (149,3 KB)
  - src/storage/mod.rs (143,4 KB)
  - src/editing_studio/timeline_edit.rs (133,6 KB)
  - src/sites/flow_browser.rs (130,1 KB)
  - src/editing_studio/timeline_edit/tests.rs (123,8 KB)
  - src/ui_bridge/studio_motion_ops.rs (120,6 KB)
  - src/editing_studio/design.rs (118,6 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116,8 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (112,1 KB)
  - src/agent_runtime/contract.rs (110,3 KB)
  - src/editing_studio/workspace/composition_render.rs (109,6 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109,6 KB)
  - src/editing_studio/template_macro.rs (109,0 KB)
UI v2 src/ > 45 KB: 0
```
