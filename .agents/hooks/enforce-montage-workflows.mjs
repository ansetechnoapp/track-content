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

const ENCAPSULATED_WORKERS = [
  {
    file: "subject-mask-onnx.py",
    parent: "track-content-desktop --compact editing-studio subject-mask extract",
  },
  {
    file: "visual-human-detection.py",
    parent: "track-content-desktop --compact editing-studio subject-mask probe",
  },
  {
    file: "edge-tts-word-sync.py",
    parent: "track-content-desktop --compact editing-studio captions generate",
  },
  {
    file: "gemini-tts-runner.mjs",
    parent: "track-content-desktop --compact editing-studio audio voice ...",
  },
  {
    file: "gemini-tts-demo.mjs",
    parent: "track-content-desktop --compact editing-studio audio voice ...",
  },
  {
    file: "studio-render.mjs",
    parent: "track-content-desktop --compact editing-studio timeline preview",
  },
  {
    file: "scene_media_processor.py",
    parent: "pnpm run agent:scripts -- run video.scene-media-acquire",
  },
];

const DESKTOP_SQLITE_RE = /TrackContent[\\/]Desktop[\\/][^"'\s]*\.(?:db|sqlite|sqlite3)\b/i;
const DB_CLIENT_RE = /\b(?:sqlite3|python|python3|py|node)\b/i;

function deny(reason) {
  process.stdout.write(JSON.stringify({ decision: "deny", reason }));
  process.exit(0);
}

function isPureSearchCommand(cmd) {
  const trimmed = cmd.trim();
  if (!/^(?:Select-String|rg|grep|git\s+(?:log|grep|diff|show)|Get-Content|type|cat)\b/i.test(trimmed)) {
    return false;
  }
  return !/[;&|]\s*(?:npm|npx|remotion|hyperframes|ffmpeg|node|python|sqlite3)\b/i.test(trimmed);
}

function isPureTestCommand(cmd) {
  const trimmed = cmd.trim();
  if (!/^(?:node\s+--test|pnpm\s+(?:run\s+)?test|cargo\s+test|pytest)\b/i.test(trimmed)) {
    return false;
  }
  return !/[;&|]\s*(?:npm|npx\s+(?:remotion|hyperframes)|remotion\s+render|hyperframes\s+render|sqlite3)\b/i.test(trimmed);
}

function checkRunCommand(cmd) {
  if (typeof cmd !== "string" || !cmd.trim()) return null;
  if (isPureSearchCommand(cmd) || isPureTestCommand(cmd)) return null;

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

  for (const worker of ENCAPSULATED_WORKERS) {
    const escaped = worker.file.replaceAll(".", "\\.");
    const re = new RegExp(`\\b(?:node|python|python3|py)\\b.*?\\btools[\\\\/]${escaped}\\b`, "i");
    if (re.test(cmd)) {
      return `Worker interne encapsulé (${worker.file}). Passer par la commande parente : ${worker.parent}.`;
    }
  }

  if (DB_CLIENT_RE.test(cmd) && DESKTOP_SQLITE_RE.test(cmd)) {
    return "Règle 02 Track Content : accès direct à la base SQLite Desktop interdit. Utiliser les commandes CLI track-content-desktop --compact.";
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
