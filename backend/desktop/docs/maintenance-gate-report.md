# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2027-01-01 04:28:00
- **Duration :** 704s
- **Cargo jobs :** 8 (all 8 logical CPUs (max-performance default)); clippy: --workspace --bins --tests; test: --workspace --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 6.3s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.9s | Rust >200KB: 0 \| Rust 100-200KB: 14 (excl. 50 test files) \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 145.1s | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | 426.3s | test result: ok. 321 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 29.44s \| test result: ok. 150 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 32.24s \| test result: ok. 1411 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 283.00s \| test result: ok. 475 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 46.50s \| test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 31.37s |
| 6. UI v2 (pnpm check & build) | **PASS** | 125.2s | 0 svelte-check errors (check: 73.9s, build: 51.2s), dist built (entry: 92.7 KB (limit 205 KB), largest: 186.2 KB, total: 3168.3 KB, 150 assets). |

## Details: 2. Modularity Budget

```text
Production Rust > 200 KB: 0 (excluded pure test files: 50)
Production Rust 100-200 KB: 14
  - src/dossiers.rs (177.9 KB)
  - src/editing_studio/text_audio.rs (170.1 KB)
  - src/editing_studio/composition.rs (150.4 KB)
  - src/storage/mod.rs (140.7 KB)
  - src/editing_studio/timeline_edit.rs (135.6 KB)
  - src/editing_studio/motion_craft.rs (129.9 KB)
  - src/editing_studio/design.rs (128.3 KB)
  - src/ui_bridge/studio_motion_ops.rs (120.6 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (114.2 KB)
  - src/agent_runtime/contract.rs (109.8 KB)
  - src/editing_studio/template_macro.rs (109.8 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109.4 KB)
  - src/ui_bridge/studio_timeline_ops.rs (105.2 KB)
  - src/sites/media_helpers.rs (101.9 KB)
UI v2 src/ > 45 KB: 0
```
