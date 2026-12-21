# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-21 00:39:46
- **Duration :** 612,3s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 3,2s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0,3s | Rust >200KB: 0 \| Rust 100-200KB: 15 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 91,8s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 427,6s | test result: ok. 265 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 32.98s \| test result: ok. 121 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 34.73s \| test result: ok. 1029 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 240.70s \| test result: ok. 338 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 34.98s \| test result: ok. 338 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 34.00s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.10s |
| 6. UI v2 (pnpm check & build) | **PASS** | 89,4s | 0 svelte-check errors, dist built (entry: 76,3 KB (limit 205 KB), largest: 155,8 KB, total: 2376,2 KB, 124 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 15
  - src/dossiers.rs (177,9 KB)
  - src/editing_studio/text_audio.rs (169,8 KB)
  - src/editing_studio/composition.rs (149,3 KB)
  - src/storage/mod.rs (143,4 KB)
  - src/editing_studio/timeline_edit.rs (133,6 KB)
  - src/editing_studio/timeline_edit/tests.rs (123,8 KB)
  - src/sites/flow_browser.rs (121,4 KB)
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
