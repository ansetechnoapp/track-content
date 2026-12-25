#!/usr/bin/env node
/**
 * Antigravity PreToolUse hook for Track Content montage workflows.
 * Emits strict protojson ({} or { decision: "deny", reason: "..." }) and fails open
 * on malformed stdin. Never blocks read-only search commands.
 */
import fs from "node:fs";

const MEDIA_EXT_PATTERN = "(?:mp4|mov|webm|mkv|avi|wav|mp3|m4a|flac|png|jpg|jpeg|webp)";
const PROJECT_PRODUCTION_MEDIA_RE = new RegExp(
  `project[\\\\/]\\d{8,}[\\\\/]production[\\\\/][^\\s"']+\\.${MEDIA_EXT_PATTERN}\\b`,
  "i",
);

const RETIRED_SCRIPTS = [
  {
    pattern: /\btools[\\/]capcut-overlay-insert\.mjs\b/i,
    reason: "Script retiré (capcut-overlay-insert.mjs). Utiliser le Studio natif via track-content-desktop editing-studio pipeline status / timeline edit.",
  },
  {
    pattern: /\btools[\\/]generate-voice-auditions\.mjs\b/i,
    reason: "Script retiré (generate-voice-auditions.mjs). Les auditions vocales se pilotent via le Studio de montage (Audio → Sources).",
  },
  {
    pattern: /\btools[\\/]generate-voice-narration\.mjs\b/i,
    reason: "Script retiré (generate-voice-narration.mjs). Utiliser la narration Studio ou audio.voice-narration-duo via pnpm run agent:scripts.",
  },
  {
    pattern: /\btools[\\/]voice-review-status\.mjs\b/i,
    reason: "Script retiré (voice-review-status.mjs). Consulter la revue audio dans Studio → Audio → Sources.",
  },
  {
    pattern: /\btools[\\/]voice-narration-review-status\.mjs\b/i,
    reason: "Script retiré (voice-narration-review-status.mjs). Consulter la revue audio dans Studio → Audio → Sources.",
  },
  {
    pattern: /\btools[\\/]capcut_split\.py\s+(?:split|remove)\b/i,
    reason: "Écriture directe CapCut non liée désactivée (capcut_split.py split|remove). Passer par le Studio de montage natif ou un run approuvé.",
  },
];

function deny(reason) {
  process.stdout.write(JSON.stringify({ decision: "deny", reason }));
  process.exit(0);
}

function isPureSearchCommand(cmd) {
  const trimmed = cmd.trim();
  if (!/^(?:Select-String|rg|grep|git\s+(?:log|grep|diff|show)|Get-Content|type|cat)\b/i.test(trimmed)) {
    return false;
  }
  return !/[;&|]\s*(?:npm|npx|remotion|hyperframes|ffmpeg|node|python)\b/i.test(trimmed);
}

function checkRunCommand(cmd) {
  if (typeof cmd !== "string" || !cmd.trim()) return null;
  if (isPureSearchCommand(cmd)) return null;

  if (/(?:^|[;&|]\s*)npm(?:\.cmd|\.exe)?\s+(?:install|i|ci|run|test|exec|add|remove)\b/i.test(cmd)) {
    return "Règle 02/07 Track Content : npm est interdit. Utiliser exclusivement pnpm.";
  }

  if (/(?:^|[;&|]\s*)(?:npx\s+)?(?:remotion|hyperframes)\s+render\b/i.test(cmd)) {
    return "Règle 08 Track Content : moteur unique NativeUnified. Utiliser track-content-desktop editing-studio timeline preview ou editing-studio motion craft-render.";
  }

  for (const rule of RETIRED_SCRIPTS) {
    if (rule.pattern.test(cmd)) {
      return rule.reason;
    }
  }

  if (/\bffmpeg(?:\.exe)?\b/i.test(cmd) && PROJECT_PRODUCTION_MEDIA_RE.test(cmd)) {
    return "Règle 02 Track Content : aucun binaire média ne doit être écrit dans project/<folderId>/production/. Placer les médias dans medias/<folderId>/ et utiliser track-content-desktop editing-studio.";
  }

  return null;
}

function checkWriteFile(targetPath) {
  if (typeof targetPath !== "string" || !targetPath.trim()) return null;
  const normalized = targetPath.replaceAll("\\", "/");

  if (new RegExp(`/project/\\d{8,}/production/[^"'\\s]+\\.${MEDIA_EXT_PATTERN}$`, "i").test(`/${normalized}`)
    || new RegExp(`^project/\\d{8,}/production/[^"'\\s]+\\.${MEDIA_EXT_PATTERN}$`, "i").test(normalized)) {
    return "Règle 02 Track Content : aucun binaire média ne doit être écrit dans project/<folderId>/production/. Utiliser medias/<folderId>/.";
  }

  const projectScriptMatch = normalized.match(/(?:^|\/)project\/(\d{8,})\/(.+)\.(?:mjs|py)$/i);
  if (projectScriptMatch) {
    const inside = projectScriptMatch[2];
    if (!inside.startsWith("production/code/")) {
      return "Règle 02 (Code & Artefacts) : le code sur-mesure d'un projet doit résider dans project/<folderId>/production/code/ (ou passer par track-content-desktop editing-studio pipeline).";
    }
  }

  return null;
}

try {
  const raw = fs.readFileSync(0, "utf8");
  const payload = raw ? JSON.parse(raw) : {};
  const toolName = payload?.toolCall?.name;
  const args = payload?.toolCall?.args || {};

  if (toolName === "run_command") {
    const reason = checkRunCommand(args.CommandLine);
    if (reason) deny(reason);
  } else if (toolName === "write_file") {
    const reason = checkWriteFile(args.Path);
    if (reason) deny(reason);
  }
} catch {
  // Fail open on unexpected stdin so normal tool execution is never disrupted.
}

process.stdout.write("{}");
