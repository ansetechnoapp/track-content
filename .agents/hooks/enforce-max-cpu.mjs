#!/usr/bin/env node
/**
 * Hook PreToolUse (Antigravity et Claude Code) : 100 % des cœurs logiques pour Cargo
 * et Invoke-MaintenanceGate.ps1. Règle : memory/agents/02-budget-automatisation.md.
 *  1. Retire les bridages hérités (`--jobs N`, `-j N`, `-Jobs N`) quand 0 < N < nombre de cœurs.
 *  2. Ajoute les variables de build `release` rapide à un `cargo build --release` direct
 *     (jamais au packaging final par Build-DesktopPackage.ps1).
 */
import os from "node:os";
import { NO_DECISION, readToolCall, respond, rewriteResponse } from "./lib/hook-io.mjs";

const maxCpus = typeof os.availableParallelism === "function"
  ? os.availableParallelism()
  : os.cpus().length;

const RELEASE_ENV = [
  ["CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16"],
  ["CARGO_PROFILE_RELEASE_LTO", "off"],
  ["CARGO_PROFILE_RELEASE_INCREMENTAL", "true"],
];

/** Commandes qui citent du texte sans l'exécuter : ne jamais modifier ce qu'elles cherchent ou écrivent. */
const TEXT_ONLY_COMMAND = /^(?:git|grep|rg|sed|awk|cat|echo|printf|Select-String|Get-Content|Write-Output|Write-Host)\b/i;

/** Découpe une ligne en commandes et séparateurs, sans couper à l'intérieur des guillemets. */
function splitCommands(line) {
  const parts = [];
  let current = "";
  let quote = null;
  for (const char of line) {
    if (quote) {
      if (char === quote) quote = null;
      current += char;
    } else if (char === '"' || char === "'") {
      quote = char;
      current += char;
    } else if (/[;&|\n]/.test(char)) {
      parts.push(current, char);
      current = "";
    } else {
      current += char;
    }
  }
  parts.push(current);
  return parts;
}

function dropLowJobs(text, pattern) {
  return text.replace(pattern, (match, count) => {
    const jobs = Number.parseInt(count, 10);
    return jobs > 0 && jobs < maxCpus ? "" : match;
  });
}

function unthrottle(command) {
  if (TEXT_ONLY_COMMAND.test(command.trim())) return command;
  let next = command;
  if (/\bcargo\s+(?:build|check|clippy|test|run|bench)\b/i.test(next)) {
    next = dropLowJobs(next, /\s+(?:--jobs(?:=|\s+)|-j\s*)(\d+)\b/g);
  }
  if (/Invoke-MaintenanceGate\.ps1\b/i.test(next)) {
    next = dropLowJobs(next, /\s+-Jobs(?::|\s+)(\d+)\b/gi);
  }
  return next;
}

function isDirectReleaseBuild(command) {
  return !TEXT_ONLY_COMMAND.test(command.trim())
    && /\bcargo\s+build\b.*\s--release\b/i.test(command);
}

function releasePrefix(shell) {
  if (shell === "bash") {
    return `export ${RELEASE_ENV.map(([name, value]) => `${name}=${value}`).join(" ")}; `;
  }
  return RELEASE_ENV.map(([name, value]) => `$env:${name}='${value}'; `).join("");
}

function rewriteCommandLine(line, shell) {
  const commands = splitCommands(line);
  let next = commands.map(unthrottle).join("");
  if (
    commands.some(isDirectReleaseBuild)
    && !/Build-DesktopPackage/i.test(line)
    && !/CARGO_PROFILE_RELEASE_CODEGEN_UNITS/i.test(line)
  ) {
    next = releasePrefix(shell) + next;
  }
  return next === line ? null : next;
}

const call = readToolCall();
const rewritten = call?.kind === "command" ? rewriteCommandLine(call.value, call.shell) : null;
respond(rewritten === null
  ? NO_DECISION
  : rewriteResponse(
    call,
    rewritten,
    `Auto-debridled to 100% logical CPUs (${maxCpus} threads) per memory/agents/02-budget-automatisation.md`,
  ));
