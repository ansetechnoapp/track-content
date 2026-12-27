# Bridge v3.0.1 Audit Remediation Report

- **Global status:** **SUCCES**
- **Validation date:** 2026-12-10
- **Watcher version:** `3.0.1`
- **Current file sizes:** `scripts/bridge-watch.ps1` 98697 bytes; `Capture-PerfBaseline.ps1` 11987 bytes; this report 00011745 bytes.

## Audit corrections

1. `Invoke-QueryRequest` converts request lines to strings (using a `value` property when present), supports a single-file rg fallback, skips excluded directories, and applies separate limits: 80 rg lines and 200 git-diff/slice lines.
2. `uiTouched` now becomes false only when the incoming ZIP itself contains `native/track-content-desktop/resources/ui-v2/dist/index.html`; a pre-existing local dist file no longer suppresses the UI build.
3. `Write-BridgeRules` uses a single-quoted here-string. It is now called before the unchanged-snapshot early return, so startup repairs previously corrupted rule text even when the source snapshot did not change.
4. Log discovery prunes Chromium/WebView2/cache directories, rejects files with a NUL in their first 512 bytes, filters INFO and `error=NONE`, normalizes timestamps/PIDs for grouping, and keeps the watcher's last 50 lines in the bounded runtime tail.
5. Async command redirection uses corrected `cmd.exe` quoting; Cargo tests use `-- --test-threads=1`; a failed Clippy run can never schedule tests. Bundle reports label docs-only skips and Clippy-proven checks, and conflicts write build history plus an idle status.
6. Pulse WebView2/CEF counts include only descendants of `track-content-desktop.exe`; both are zero when Desktop is not running.
7. `rustSourceTop12` is filtered to `*.rs` only; the UI source list remains unchanged.

## Required validation gates, in order

### 1. Strict ASCII

Exact output:

```text
scripts/bridge-watch.ps1 -> non-ASCII bytes: 0
native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -> non-ASCII bytes: 0
```

### 2. PowerShell AST

Exact output:

```text
scripts/bridge-watch.ps1 -> parse errors: 0
native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -> parse errors: 0
```

### 3. Performance baseline

Command:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 2 -IntervalSeconds 1
```

Exact output:

```text
Performance baseline saved: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json
perf-baseline.json -> valid JSON; bytes: 5624; appRunning: False; sampleCount: 2; rustSourceTop12: 12 .rs files
```

The JSON is below 15 KB; all 12 `rustSourceTop12` entries have the `.rs` extension.

### 4. Query request

`query-request.txt` contained `git-status`, `rg "Write-DriveFileAtomic" --path scripts/bridge-watch.ps1`, and `slice scripts/bridge-watch.ps1 1 120`.

Exact verification output:

```text
Query result -> requests: 3; OK: 3; rg match: True; slice lines: 120; query-request removed: True
```

The request was processed by a live `3.0.1` watcher. All three commands returned OK.

### 5. Clean watcher restart

Exact output:

```text
Clean restart -> watcherVersion=3.0.1; state=idle; fastPathReady=True; pid=11844; activeScopeCount=3
Bridge rules -> required literal paths/fields intact; NUL bytes: 0
latest-errors.md:
# Latest Errors
```

The watcher remained active at final inspection. The regenerated rules contain literal `05_context/`, `04_reports/`, `release-manifest.json`, and `baseSnapshotSha256` text, with no NUL bytes.

## Focused regression checks

- Query fallback: unique-file search succeeded; an excluded `target/` directory was not searched; simulated `{value, PSPath}` request objects were normalized.
- Logs: cache/CEF paths and NUL-containing files were skipped; INFO and `error=NONE` were filtered; timestamp/PID variants grouped as `x3`; the last 50 watcher lines remained in `runtime-tail.log` under the size cap.
- Build behavior: Clippy failure plus successful `cargo check` did not schedule `cargo_test`; docs-only report gates were marked `SKIP (docs-only bundle)`; a successful Clippy pass reported `OK (proven by clippy)`.
- A spaced-path `cmd.exe` redirection test succeeded. Synthetic ZIP checks confirmed that local dist presence does not suppress the UI rebuild, ZIP inclusion does, and a conflict adds history and returns the status to idle.
- Desktop process-tree checks counted only WebView2/CEF descendants and returned zero when no Desktop root existed.

No new bundle was submitted, so no Cargo/pnpm build was launched. No `.rs`, `Cargo.toml`, `Cargo.lock`, or `resources/ui-v2/` file was modified. The pre-existing `native/track-content-desktop/docs/INDEX.md` worktree change was not touched. The earlier, separately verified v3 purge result (82 ZIPs removed, 85 to 3) is retained below as historical context and was not rerun for this audit.

## Historical v3.0.0 implementation and validation record

- **Global status:** **SUCCES**
- **Target version:** `3.0.0`
- **Validation date:** 2026-12-10

## Files created or modified

| File | Change | Size |
|---|---|---:|
| `scripts/bridge-watch.ps1` | Replaced with the v3 watcher | 86384 bytes |
| `native/track-content-desktop/packaging/Capture-PerfBaseline.ps1` | Created; ASCII-only, below 12 KB | 11916 bytes |
| `native/track-content-desktop/docs/bridge-v3/BRIDGE-V3-REPORT.md` | Created | 00006824 bytes |

No `.rs`, `Cargo.toml`, `Cargo.lock`, or `resources/ui-v2/` file was modified. `.bridge-state/` is excluded locally through `.git/info/exclude`; it is not part of the tracked worktree.

## Implementation summary

- Added fixed-name, SHA-256-aware Drive writes with UTF-8 without BOM, direct target writes, five transient-lock retries, and progressive backoff.
- Added the local processed-bundle registry, legacy-state migration, conservative ZIP pruning, backup retention, and compact JSONL build history. The effective initial purge removed **82 ZIPs** (85 to 3); an idempotency run removed 0 more. No backups were purged.
- Added the compact `repo-pulse.json`, filtered codebase index, read-only bridge script indexing, and refreshed bridge rules.
- Added a closed command allowlist for `query-request.txt`, bounded results/timeouts, explicit injection rejection, and request deletion after result publication.
- Added bounded live error/tail files and ephemeral maintenance. Recursive log discovery runs in a background job so it does not hold up the 1.5-second request/build loop.
- Added non-blocking Cargo/pnpm build steps, docs-only fast path, UI v2 source checks, the unified Clippy/check fallback, CPU job selection, status heartbeats, and the bounded performance-request hook.
- Added `Capture-PerfBaseline.ps1` with bounded sampling, process-tree categories, artifact/source-size summaries, quality-gate timings, and optional three-second CLI inspection.

## Validation gates

### 1. ASCII-only controls

Exact output:

```text
scripts/bridge-watch.ps1 -> non-ASCII bytes: 0
native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -> non-ASCII bytes: 0
```

### 2. PowerShell AST parse

Exact output:

```text
scripts/bridge-watch.ps1 -> parse errors: 0
native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -> parse errors: 0
```

### 3. Performance baseline test

Command:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 2 -IntervalSeconds 1
```

Exact output and checks:

```text
Performance baseline saved: G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json
perf-baseline.json -> valid JSON; bytes: 5632; appRunning: False; sampleCount: 2
```

The JSON parsed successfully and is below 15 KB. With Desktop closed, process category counts were zero and no capture error was reported.

### 4. Initial purge and generated context/live files

The effective purge run reported:

```text
Before prune -> zip files: 85; indexed files: 845
Bridge v3 prune complete: 82 bundle(s), 0 backup(s).
repo-pulse.json -> bytes: 1943
codebase-index.md -> bytes: 75576
latest-errors.md -> bytes: 19
runtime-tail.log -> bytes: 47084
build-history.jsonl -> bytes: 0
After prune -> zip files: 3; indexed files: 845; index excludes runtime/work: True
```

A final idempotency run after the last script update reported:

```text
Before prune -> zip files: 3; indexed files: 845
Bridge v3 prune complete: 0 bundle(s), 0 backup(s).
repo-pulse.json -> bytes: 1941
codebase-index.md -> bytes: 75576
latest-errors.md -> bytes: 19
runtime-tail.log -> bytes: 1
build-history.jsonl -> bytes: 0
After prune -> zip files: 3; indexed files: 845; index excludes runtime/work: True; watcher indexed: True
```

The required files existed, all live files and `repo-pulse.json` were below their size limits, `runtime/` and `work/` were absent from the index, and `scripts/bridge-watch.ps1` was present in the index. The index count was **845 before and after** both checks.

### 5. Query security test

The request contained the valid `rg "fn main"` query and the injection attempt `rg foo; whoami`. Exact output:

```text
query-result.md relevant output:
- Total duration: 681 ms
## `rg "fn main" --path native/track-content-desktop/src/desktop_main.rs`
- Status: **OK**
- Duration: 579 ms
157:fn main() {
- Status: **ERROR**
- Duration: 35 ms
Shell metacharacter rejected.
query-request.txt removed: True
```

The valid request returned a source match; the shell metacharacter attempt was rejected and was not executed.

### 6. Clean watcher restart

Exact output:

```text
Stopped prior Bridge v3 watcher PID 6616.
Started clean Bridge v3 watcher PID: 30260
bridge-status.json -> watcherVersion=3.0.0; state=idle; fastPathReady=True; pid=30260
```

The watcher remained running at final inspection, and the status file still reported version `3.0.0`, state `idle`, and `fastPathReady: true`.

## Final artifact sizes

| Bridge artifact | Size at final inspection |
|---|---:|
| `05_context/repo-pulse.json` | 1941 bytes |
| `05_context/codebase-index.md` | 75576 bytes |
| `04_reports/perf-baseline.json` | 5632 bytes |
| `04_reports/bridge-status.json` | 849 bytes |
| `04_reports/query-result.md` | 367 bytes |
| `04_reports/live/latest-errors.md` | 19 bytes |
| `04_reports/live/runtime-tail.log` | 1 byte |
| `04_reports/live/build-history.jsonl` | 0 bytes |

The local processed-bundle registry has 145 entries; all have a `processedAt` value. All 3 retained ZIPs have a matching full SHA-256. Sixty historical entries retain only their original 12-character SHA prefix because their ZIP files are no longer present to recompute; those entries are not used to authorize deletion of an unprocessed archive.

## Notes for the Architect

- The first read-only inventory showed 145 ZIPs; the confirmed purge invocation began with 85. The intervening reduction of 60 archives could not be attributed conclusively to a completed validation run, so only the verified 82 deletions (85 to 3) are reported as the v3 purge result.
- No new bundle was submitted during these gates, so the end-to-end pnpm/Cargo build path and the docs-only bundle path were not exercised. The mandated baseline, purge, query-security, and restart gates all passed.
- At final inspection the watcher was still alive and updating its heartbeat. The generated index did not yet list this new report: its active snapshot scope is the five paths shown in `bridge-status.json`, and this report is outside that scope. No scope change was made just to force the report into the snapshot.
