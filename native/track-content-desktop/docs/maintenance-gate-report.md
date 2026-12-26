# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-26 02:52:40
- **Duration :** 1020,8s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); targets: --workspace --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 5,0s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0,5s | Rust >200KB: 0 \| Rust 100-200KB: 16 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 135,0s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 770,3s | test result: ok. 299 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 33.11s \| test result: ok. 124 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 44.44s \| test result: ok. 1226 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 354.84s \| test result: ok. 381 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 53.29s \| test result: ok. 381 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 46.41s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 29.73s |
| 6. UI v2 (pnpm check & build) | **PASS** | 109,7s | 0 svelte-check errors, dist built (entry: 85,3 KB (limit 205 KB), largest: 178,2 KB, total: 2804,1 KB, 132 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 16
  - src/dossiers.rs (177,9 KB)
  - src/editing_studio/text_audio.rs (170,1 KB)
  - src/editing_studio/composition.rs (147,7 KB)
  - src/storage/mod.rs (140,7 KB)
  - src/sites/flow_browser.rs (136,5 KB)
  - src/editing_studio/timeline_edit.rs (134,0 KB)
  - src/editing_studio/timeline_edit/tests.rs (123,8 KB)
  - src/editing_studio/motion_craft.rs (122,3 KB)
  - src/ui_bridge/studio_motion_ops.rs (120,6 KB)
  - src/editing_studio/design.rs (118,6 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116,8 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (112,1 KB)
  - src/editing_studio/template_macro.rs (109,8 KB)
  - src/agent_runtime/contract.rs (109,6 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109,4 KB)
  - src/ui_bridge/studio_timeline_ops.rs (100,4 KB)
UI v2 src/ > 45 KB: 0
```
