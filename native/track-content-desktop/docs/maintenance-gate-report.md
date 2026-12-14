# Maintenance & Quality Gate Report - Track Content Desktop

- **Date :** 2026-12-14 20:57:25
- **Duration :** 89.3s
- **Cargo jobs :** 2 (-Jobs parameter); targets: --bins --tests
- **Overall Status :** **PASS** (FAIL: 0, WARN: 0)

## Gate Summary

| Gate | Status | Duration | Summary |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 5.8s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.2s | Rust >200KB: 0 \| Rust 100-200KB: 15 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (--bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 2.4s | 0 Clippy warnings/errors (--bins --tests). |
| 5. Cargo Test | **SKIP** | 0.0s | Skipped via -SkipTests. |
| 6. UI v2 (pnpm check & build) | **PASS** | 80.7s | 0 svelte-check errors, dist built (entry: 302.1 KB, largest: 302.1 KB, total: 2080 KB, 97 assets). |

## Details: 2. Modularity Budget

```text
Rust > 200 KB: 0
Rust 100-200 KB: 15
  - src/storage.rs (198.7 KB)
  - src/dossiers.rs (177.9 KB)
  - src/editing_studio/text_audio.rs (169.8 KB)
  - src/editing_studio/composition.rs (148.5 KB)
  - src/editing_studio/timeline_edit.rs (133.6 KB)
  - src/editing_studio/timeline_edit/tests.rs (123.6 KB)
  - src/ui_bridge/studio_motion_ops.rs (120.5 KB)
  - src/editing_studio/design.rs (118.6 KB)
  - src/sites/flow_browser.rs (118.5 KB)
  - src/editing_studio/workspace/composition_editor/tests.rs (116.2 KB)
  - src/agent_cli/editing_studio/script_visuals.rs (112.2 KB)
  - src/agent_runtime/contract.rs (110.7 KB)
  - src/editing_studio/workspace/composition_render.rs (109.6 KB)
  - src/editing_studio/workspace/composition_editor/clip_clipboard.rs (109.5 KB)
  - src/editing_studio/template_macro.rs (108.9 KB)
UI v2 src/ > 45 KB: 0
```
