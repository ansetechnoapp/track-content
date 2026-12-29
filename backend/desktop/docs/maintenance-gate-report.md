# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-29 19:12:17
- **Duration :** 849,8s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 4,5s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0,3s | Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 25,5s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 713,1s | test result: ok. 312 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 43.62s \| test result: ok. 133 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 53.74s \| test result: ok. 1353 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 354.53s \| test result: ok. 463 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 50.90s \| test result: ok. 463 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 39.35s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 26.88s |
| 6. UI v2 (pnpm check & build) | **PASS** | 106,2s | 0 svelte-check errors, dist built (entry: 91,5 KB (limit 205 KB), largest: 182,8 KB, total: 3075,4 KB, 146 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 17
  - src/dossiers.rs (177,9 KB)
  - src/editing_studio/text_audio.rs (170,1 KB)
  - src/sites/flow_browser.rs (164,1 KB)
  - src/editing_studio/composition.rs (150,4 KB)
  - src/storage/mod.rs (140,7 KB)
  - src/editing_studio/timeline_edit.rs (135,6 KB)
  - src/editing_studio/design.rs (128,3 KB)
  - src/editing_studio/motion_craft.rs (126,4 KB)
  - src/editing_studio/timeline_edit/tests.rs (123,8 KB)
  - src/ui_bridge/studio_motion_ops.rs (120,6 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116,8 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (113,3 KB)
  - src/agent_runtime/contract.rs (109,8 KB)
  - src/editing_studio/template_macro.rs (109,8 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109,4 KB)
  - src/ui_bridge/studio_timeline_ops.rs (105,2 KB)
  - src/sites/media_helpers.rs (100,4 KB)
UI v2 src/ > 45 KB: 0
```
