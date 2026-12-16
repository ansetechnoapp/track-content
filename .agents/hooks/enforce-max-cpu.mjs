#!/usr/bin/env node
/**
 * Antigravity PreToolUse hook for Track Content (memory/agents/02-budget-automatisation.md).
 * Enforces 100% logical CPU allocation on Cargo & Invoke-MaintenanceGate.ps1 commands:
 *  1. Strips legacy throttling flags (`--jobs N` / `-j N` on cargo, `-Jobs N` on Invoke-MaintenanceGate.ps1)
 *     whenever 0 < N < os.availableParallelism().
 *  2. Auto-injects fast incremental release env vars (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`,
 *     `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_INCREMENTAL=true`) on direct
 *     `cargo build --release` commands (excluding final packaging via Build-DesktopPackage.ps1).
 */
import os from 'node:os';
import fs from 'node:fs';

const maxCpus = typeof os.availableParallelism === 'function'
  ? os.availableParallelism()
  : os.cpus().length;

function rewriteCommandLine(cmd) {
  if (typeof cmd !== 'string' || cmd.length === 0) return null;
  // Never rewrite search/inspection commands looking for literal "jobs 2" text in files/git.
  const trimmed = cmd.trim();
  if (/^(Select-String|rg|grep|git\s+(log|grep|diff))\b/i.test(trimmed) && !/\bcargo\s+(build|check|clippy|test|run)\b/i.test(trimmed)) {
    return null;
  }

  let next = cmd;

  // 1. Strip throttling `--jobs <N>` or `-j <N>` on cargo invocations when 1 <= N < maxCpus.
  if (/\bcargo\s+(build|check|clippy|test|run|bench)\b/i.test(next)) {
    next = next.replace(/\s+(?:--jobs(?:=|\s+)|-j\s*)(\d+)\b/g, (match, numStr) => {
      const n = Number.parseInt(numStr, 10);
      if (Number.isFinite(n) && n > 0 && n < maxCpus) {
        return '';
      }
      return match;
    });
  }

  // 2. Strip throttling `-Jobs <N>` on Invoke-MaintenanceGate.ps1 when 1 <= N < maxCpus.
  if (/Invoke-MaintenanceGate\.ps1\b/i.test(next)) {
    next = next.replace(/\s+-Jobs(?::|\s+)(\d+)\b/gi, (match, numStr) => {
      const n = Number.parseInt(numStr, 10);
      if (Number.isFinite(n) && n > 0 && n < maxCpus) {
        return '';
      }
      return match;
    });
  }

  // 3. Debridle direct `cargo build ... --release` validation builds (unless Build-DesktopPackage or already set).
  if (
    /\bcargo\s+build\b[^\r\n;|&]*\s--release\b/i.test(next) &&
    !/Build-DesktopPackage/i.test(next) &&
    !/CARGO_PROFILE_RELEASE_CODEGEN_UNITS/i.test(next)
  ) {
    const prefix = "$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS='16'; $env:CARGO_PROFILE_RELEASE_LTO='off'; $env:CARGO_PROFILE_RELEASE_INCREMENTAL='true'; ";
    next = prefix + next;
  }

  return next !== cmd ? next : null;
}

try {
  const raw = fs.readFileSync(0, 'utf8');
  const payload = raw ? JSON.parse(raw) : {};
  const toolName = payload?.toolCall?.name;
  const cmd = payload?.toolCall?.args?.CommandLine;

  if (toolName === 'run_command' && typeof cmd === 'string') {
    const rewritten = rewriteCommandLine(cmd);
    if (rewritten !== null) {
      process.stdout.write(JSON.stringify({
        decision: 'allow',
        reason: `Auto-debridled to 100% logical CPUs (${maxCpus} threads) per memory/agents/02-budget-automatisation.md`,
        overwrite: {
          CommandLine: rewritten,
        },
      }));
      process.exit(0);
    }
  }
} catch {
  // Fail open on unexpected stdin so normal tool execution is never disrupted.
}

process.stdout.write('{}');
