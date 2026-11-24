import fs from "node:fs/promises";
import path from "node:path";

const root = path.resolve("native/track-content-desktop/src");
const tokenNames = [
  "APP_BG", "STRIP", "PANEL", "PANEL_HEADER", "PANEL_RAISED", "CANVAS", "PLAYER_BG",
  "GUTTER", "ROW_SELECTED", "SEPARATOR", "HOVER", "ACTIVE", "MENU_PRESSED_BG", "INPUT_BG",
  "ACCENT", "ACCENT_HOVER", "TEXT", "TEXT_MUTED", "TEXT_DISABLED", "TEXT_ICON",
  "TRACK_HIDDEN_CLIP_BORDER", "ON_ACCENT", "ERROR", "WARNING", "PLAYHEAD", "PLAYHEAD_HANDLE",
  "TEXTURE_TINT", "GRID", "BACKDROP", "COMMENT_TO_VERIFY", "COMMENT_RESOLVED", "COMMENT_OPEN",
  "CLIP_VIDEO_BODY", "CLIP_VIDEO_HEAD", "CLIP_IMAGE_BODY", "CLIP_IMAGE_HEAD", "CLIP_TEXT_BODY",
  "CLIP_TEXT_HEAD", "CLIP_AUDIO_BODY", "CLIP_AUDIO_HEAD", "CLIP_SEQUENCER_BODY",
  "CLIP_SEQUENCER_HEAD", "PARTITION_VOICE_BODY", "PARTITION_MUSIC_BODY", "PARTITION_EFFECT_BODY",
  "AUDIO_TRACK_VOICE_ACCENT", "AUDIO_TRACK_MUSIC_ACCENT", "AUDIO_TRACK_EFFECT_ACCENT", "AUDIO_SOLO_GOLD",
  "AUDIO_CLIP_VOICE_BODY", "AUDIO_CLIP_VOICE_BAND", "AUDIO_CLIP_VOICE_WAVE", "AUDIO_CLIP_MUSIC_BODY",
  "AUDIO_CLIP_MUSIC_BAND", "AUDIO_CLIP_MUSIC_WAVE", "AUDIO_CLIP_EFFECT_BODY", "AUDIO_CLIP_EFFECT_BAND",
  "AUDIO_CLIP_EFFECT_WAVE", "AUDIO_CLIP_CANDIDATE_BODY", "AUDIO_CLIP_CANDIDATE_BAND",
  "AUDIO_CLIP_CANDIDATE_WAVE", "AUDIO_CLIP_CANDIDATE_EDGE", "KEYFRAME_POSITION", "KEYFRAME_SCALE",
  "KEYFRAME_ROTATION", "KEYFRAME_OPACITY",
  "TITLEBAR_CAPSULE_BG", "TITLEBAR_CAPSULE_STROKE", "SIDEBAR_BG", "ROW_HOVER_BG",
  "ACTIVE_CAPSULE_BG", "ACTIVE_CAPSULE_STROKE", "PRIMARY_BUTTON_BG", "PRIMARY_BUTTON_STROKE",
  "TEXT_PRIMARY", "TEXT_SECONDARY",
];

async function rustFiles(directory) {
  const output = [];
  for (const entry of await fs.readdir(directory, { withFileTypes: true })) {
    const target = path.join(directory, entry.name);
    if (entry.isDirectory()) output.push(...await rustFiles(target));
    else if (entry.isFile() && entry.name.endsWith(".rs")) output.push(target);
  }
  return output;
}

function importSpans(source) {
  const spans = [];
  const lines = source.split(/(?<=\n)/);
  let offset = 0;
  let activeStart = null;
  for (const line of lines) {
    if (activeStart === null && /^\s*(?:pub\([^)]*\)\s+)?use\b/.test(line)) activeStart = offset;
    if (activeStart !== null && line.includes(";")) {
      spans.push([activeStart, offset + line.length]);
      activeStart = null;
    }
    offset += line.length;
  }
  return spans;
}

function isInsideSpan(index, spans) {
  return spans.some(([start, end]) => index >= start && index < end);
}

let changedFiles = 0;
for (const file of await rustFiles(root)) {
  const isThemeDefinition = file.endsWith(`${path.sep}app${path.sep}editing_studio_theme.rs`);
  const isShellDefinition = file.endsWith(`${path.sep}app${path.sep}studio_shell_theme.rs`);
  if (isThemeDefinition) continue;
  let source = await fs.readFile(file, "utf8");
  const directThemeImport = source.includes("editing_studio_theme") || source.includes("studio_shell_theme");
  let inheritedThemeTokens = [];
  if (!directThemeImport) {
    const parentModule = `${path.dirname(file)}.rs`;
    if (parentModule === file) continue;
    let parentSource;
    try { parentSource = await fs.readFile(parentModule, "utf8"); }
    catch { continue; }
    if (!parentSource.includes("editing_studio_theme")) continue;
    for (const [start, end] of importSpans(source)) {
      const statement = source.slice(start, end);
      if (!/^\s*use\s+super(?:::|\s*\{)/.test(statement)) continue;
      if (/^\s*use\s+super::\s*\*/.test(statement)) inheritedThemeTokens.push(...tokenNames);
      inheritedThemeTokens.push(...tokenNames.filter(name => new RegExp(`\\b${name}\\b`).test(statement)));
    }
    inheritedThemeTokens.push(...tokenNames.filter(name =>
      new RegExp(`\\bsuper::${name}\\b(?!\\s*\\()`).test(source)));
    const localTokens = new Set(
      [...source.matchAll(/^\s*(?:pub\([^)]*\)\s+)?(?:const|fn)\s+([A-Z][A-Z0-9_]*)\b/gm)]
        .map((match) => match[1]),
    );
    inheritedThemeTokens = [...new Set(inheritedThemeTokens)].filter(name => !localTokens.has(name));
    if (inheritedThemeTokens.length === 0) continue;
  }
  if (isShellDefinition) {
    const marker = "pub(super) const CAPSULE_RADIUS";
    const boundary = source.indexOf(marker);
    if (boundary < 0) throw new Error(`Marqueur introuvable dans ${file}`);
    const head = source.slice(0, boundary);
    let body = source.slice(boundary);
    const bodyPattern = new RegExp(`\\b(${tokenNames.join("|")})\\b(?!\\s*\\()`, "g");
    body = body.replace(bodyPattern, "$1()");
    if (body !== source.slice(boundary)) {
      await fs.writeFile(file, head + body, "utf8");
      changedFiles += 1;
    }
    continue;
  }
  const spans = importSpans(source);
  const selectedNames = [...(directThemeImport ? tokenNames : inheritedThemeTokens)];
  if (file.endsWith(`${path.sep}app${path.sep}editing_studio_ab_ui.rs`)) {
    selectedNames.push("LINE", "MUTED", "A_FILL", "B_ACCENT", "B_FILL", "SUCCESS");
  }
  const pattern = new RegExp(`\\b(${selectedNames.join("|")})\\b(?!\\s*\\()`, "g");
  let changed = false;
  source = source.replace(pattern, (match, _name, offset) => {
    const lineStart = source.lastIndexOf("\n", offset - 1) + 1;
    const line = source.slice(lineStart, source.indexOf("\n", offset) < 0 ? source.length : source.indexOf("\n", offset));
    if (isInsideSpan(offset, spans) || /^\s*\/\//.test(line)) return match;
    changed = true;
    return `${match}()`;
  });
  if (changed) {
    await fs.writeFile(file, source, "utf8");
    changedFiles += 1;
  }
}

console.log(`Mise à jour des appels de palette dans ${changedFiles} fichiers.`);
