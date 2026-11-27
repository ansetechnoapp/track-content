import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { deflateSync } from "node:zlib";
import { DatabaseSync } from "node:sqlite";
import { runLocalCommand } from "../../../tools/local-process.mjs";

const PNG_CRC_TABLE = Uint32Array.from({ length: 256 }, (_, index) => {
  let value = index;
  for (let bit = 0; bit < 8; bit += 1) value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  return value >>> 0;
});

function pngCrc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = (crc >>> 8) ^ PNG_CRC_TABLE[(crc ^ byte) & 0xff];
  return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data = Buffer.alloc(0)) {
  const name = Buffer.from(type, "ascii");
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(pngCrc32(Buffer.concat([name, data])), 0);
  return Buffer.concat([length, name, data, checksum]);
}

function syntheticVoiceoverWaveformPng(width = 768, height = 64) {
  const stride = width * 4 + 1;
  const pixels = Buffer.alloc(stride * height);
  const center = (height - 1) / 2;
  for (let y = 0; y < height; y += 1) {
    const row = y * stride;
    pixels[row] = 0;
    for (let x = 0; x < width; x += 1) {
      const carrier = Math.abs(Math.sin(x * 0.093) * 0.52 + Math.sin(x * 0.021 + 0.8) * 0.31 + Math.sin(x * 0.31) * 0.17);
      const envelope = 5 + 22 * (0.25 + 0.75 * Math.abs(Math.sin(x * 0.013)));
      if (Math.abs(y - center) > Math.max(2, carrier * envelope)) continue;
      const offset = row + 1 + x * 4;
      pixels[offset] = 229;
      pixels[offset + 1] = 174;
      pixels[offset + 2] = 87;
      pixels[offset + 3] = 230;
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk("IHDR", header),
    pngChunk("IDAT", deflateSync(pixels)),
    pngChunk("IEND"),
  ]);
}

function makeVisualFixturePng() {
  const width = 640;
  const height = 360;
  const scanlines = Buffer.alloc(height * (1 + width * 4));
  const buildings = [92, 134, 105, 168, 119, 151, 98, 184, 126, 160, 112, 142, 101, 174, 130, 154];
  for (let y = 0; y < height; y += 1) {
    const row = y * (1 + width * 4);
    scanlines[row] = 0;
    const sky = Math.min(1, y / 245);
    const red = Math.round(35 + sky * 174);
    const green = Math.round(57 + sky * 102);
    const blue = Math.round(86 + sky * 58);
    for (let x = 0; x < width; x += 1) {
      let r = red;
      let g = green;
      let b = blue;
      const sunDistance = Math.hypot(x - 452, y - 118);
      if (sunDistance < 52) {
        r = 255;
        g = 218;
        b = 154;
      } else if (sunDistance < 75) {
        const glow = (75 - sunDistance) / 23;
        r = Math.round(r + (255 - r) * glow * 0.48);
        g = Math.round(g + (193 - g) * glow * 0.42);
        b = Math.round(b + (122 - b) * glow * 0.28);
      }
      const top = height - buildings[Math.floor(x / 40)] - 48;
      if (y >= top) {
        r = 25;
        g = 38;
        b = 52;
        const withinBuilding = x % 40;
        if (y < height - 10 && withinBuilding > 9 && withinBuilding < 14 && (y - top) % 23 < 8) {
          r = 245;
          g = 190;
          b = 112;
        }
      }
      const pixel = row + 1 + x * 4;
      scanlines[pixel] = r;
      scanlines[pixel + 1] = g;
      scanlines[pixel + 2] = b;
      scanlines[pixel + 3] = 255;
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk("IHDR", header),
    pngChunk("IDAT", deflateSync(scanlines)),
    pngChunk("IEND"),
  ]);
}

const values = new Map();
for (let index = 2; index < process.argv.length; index += 2) {
  const key = process.argv[index];
  if (!["--executable", "--output-dir", "--working-dir", "--surface", "--size", "--project-state", "--project-title", "--studio-fixture", "--theme"].includes(key) || values.has(key) || !process.argv[index + 1]) {
    throw new Error("Arguments fermés : --executable, --output-dir, --working-dir, et éventuellement --surface/--size/--project-state/--project-title/--studio-fixture/--theme.");
  }
  values.set(key, process.argv[index + 1]);
}
const executable = values.get("--executable");
const outputDir = values.get("--output-dir");
const cwd = values.get("--working-dir");
const studioFixture = values.get("--studio-fixture") || "empty";
const themeOverride = values.get("--theme");
if (themeOverride && !["light", "dark"].includes(themeOverride)) throw new Error("Thèmes diagnostiques pris en charge : light ou dark.");
if (!["empty", "empty-workspace", "review", "composition", "creative", "missing-media", "broll-assembly", "broll-empty", "motion-templates", "script-visuals", "script-source", "audio-sources", "audio-mix", "audio-empty", "audio-candidate", "chronologies", "projects-hub", "project-creation-format", "project-creation-details", "media-sourcing"].includes(studioFixture)) throw new Error("Fixtures Studio prises en charge : empty, empty-workspace, review, composition, creative, missing-media, broll-assembly, broll-empty, motion-templates, script-visuals, script-source, audio-sources, audio-mix, audio-empty, audio-candidate, chronologies, projects-hub, project-creation-format, project-creation-details ou media-sourcing.");
if (["projects-hub", "project-creation-format", "project-creation-details"].includes(studioFixture) && values.get("--surface") !== "projects") throw new Error("Les fixtures du Hub Projets exigent --surface projects.");
if (studioFixture === "media-sourcing" && values.get("--surface") !== "editing-studio-timeline") throw new Error("La fixture media-sourcing exige --surface editing-studio-timeline (le panneau Médias y est déjà ouvert).");
const voiceGeneratorProvider = process.env.TRACK_GUI_VOICE_GENERATOR_PROVIDER;
if (voiceGeneratorProvider && !["edge_tts", "gemini"].includes(voiceGeneratorProvider)) throw new Error("Moteurs de voix diagnostiques pris en charge : edge_tts ou gemini.");
const scriptSourceScenario = process.env.TRACK_GUI_SCRIPT_SOURCE_SCENARIO;
if (scriptSourceScenario && !["empty", "states", "tiny", "stress", "endpoint"].includes(scriptSourceScenario)) throw new Error("Scénarios Script source : empty, states, tiny, stress ou endpoint.");
const scriptSourceWidth = process.env.TRACK_GUI_SCRIPT_SOURCE_WIDTH;
if (scriptSourceWidth && (!Number.isFinite(Number(scriptSourceWidth)) || Number(scriptSourceWidth) < 180 || Number(scriptSourceWidth) > 520)) throw new Error("La largeur de stress Script source doit être comprise entre 180 et 520 points.");
if (scriptSourceWidth && (studioFixture !== "script-source" || values.get("--surface") !== "editing-studio-text-audio" || values.get("--size") !== "1920x1028")) throw new Error("La largeur forcée Script source exige la fixture script-source, la surface large et le viewport 1920 × 1028; la disposition empilée et les autres fixtures ignorent ce réglage.");
if (studioFixture === "missing-media" && values.get("--surface") !== "editing-studio-montage-video") throw new Error("La fixture missing-media exige --surface editing-studio-montage-video.");
if (["broll-assembly", "broll-empty"].includes(studioFixture) && !(["editing-studio-montage-video", "editing-studio-comparison", "editing-studio-comparison-four"].includes(values.get("--surface")))) throw new Error("Les fixtures B-roll exigent une surface Montage ou Comparaison.");
if (studioFixture === "motion-templates" && values.get("--surface") !== "editing-studio-montage-video") throw new Error("La fixture motion-templates exige --surface editing-studio-montage-video.");
if (studioFixture === "script-visuals" && !["editing-studio-script-visuals", "editing-studio-script-visuals-compact", "editing-studio-script-visuals-research"].includes(values.get("--surface"))) throw new Error("La fixture script-visuals exige une surface Visuels du script.");
if (studioFixture === "script-source" && !["editing-studio-text-audio", "editing-studio-text-audio-compact"].includes(values.get("--surface"))) throw new Error("La fixture script-source exige une surface Texte & audio.");
if (studioFixture === "audio-sources" && !["editing-studio-audio", "editing-studio-audio-compact"].includes(values.get("--surface"))) throw new Error("La fixture audio-sources exige une surface Audio.");
if (studioFixture === "audio-mix" && !["editing-studio-audio", "editing-studio-audio-compact"].includes(values.get("--surface"))) throw new Error("La fixture audio-mix exige une surface Audio.");
if (studioFixture === "audio-empty" && !["editing-studio-audio", "editing-studio-audio-compact"].includes(values.get("--surface"))) throw new Error("La fixture audio-empty exige une surface Audio.");
if (studioFixture === "audio-candidate" && !["editing-studio-audio", "editing-studio-audio-compact", "editing-studio-montage-video"].includes(values.get("--surface"))) throw new Error("La fixture audio-candidate exige une surface Audio ou Montage vidéo.");
if (studioFixture === "chronologies" && values.get("--surface") !== "editing-studio-montage-video") throw new Error("La fixture chronologies exige --surface editing-studio-montage-video.");
if (![executable, outputDir, cwd].every((value) => value && path.isAbsolute(value))) throw new Error("Trois chemins absolus sont requis.");
const projectTitle = values.get("--project-title")?.trim() || "Diagnostic natif — fixture synthétique";
if (projectTitle.length > 200 || /[\r\n\u0000-\u001f]/u.test(projectTitle)) throw new Error("Le titre du projet doit tenir sur une ligne et faire 200 caractères au plus.");
const escapedProjectTitle = projectTitle.replaceAll("`", "\\`");
if (!/^(?:track-content-desktop|TrackContentDesktop)\.exe$/iu.test(path.basename(executable))) throw new Error("Binaire Desktop attendu.");
await stat(executable);
await stat(cwd);
const profile = await mkdtemp(path.join(os.tmpdir(), "track-native-gui-test-"));
const userProfile = path.join(profile, "UserProfile");
const local = path.join(profile, "LocalAppData");
const roaming = path.join(profile, "Roaming");
const normalizeWorktreePath = (value) => {
  let normalized = value.replaceAll("/", "\\").replace(/^\\\\\?\\/u, "").replace(/\\+$/u, "");
  if (process.platform === "win32") normalized = normalized.toLowerCase();
  return normalized;
};
let worktreeRoot = cwd;
let primaryWorktreeRoot = null;
let worktreeId = null;
try {
  worktreeRoot = execFileSync("git", ["-C", cwd, "rev-parse", "--show-toplevel"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
    windowsHide: true,
  }).trim();
  const worktrees = execFileSync("git", ["-C", worktreeRoot, "worktree", "list", "--porcelain"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
    windowsHide: true,
  }).split(/\r?\n/u).filter((line) => line.startsWith("worktree "))
    .map((line) => line.slice("worktree ".length));
  primaryWorktreeRoot = worktrees[0] || null;
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(normalizeWorktreePath(worktreeRoot), "utf8")) {
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
  worktreeId = hash.toString(16).padStart(16, "0");
} catch {
  // Packaged snapshots without Git metadata use the isolated temporary profile below.
}
const isPrimaryWorktree = primaryWorktreeRoot
  && normalizeWorktreePath(primaryWorktreeRoot) === normalizeWorktreePath(worktreeRoot);
if (isPrimaryWorktree) {
  const rootEnvPath = path.join(worktreeRoot, ".env");
  const rootEnv = await readFile(rootEnvPath, "utf8").catch(() => "");
  if (/^\s*(?:export\s+)?TRACK_CONTENT_DESKTOP_DATA_DIR\s*=/mu.test(rootEnv)) {
    throw new Error("La capture diagnostique refuse d’écraser le profil Desktop défini dans le .env du worktree principal.");
  }
}
const data = isPrimaryWorktree || !worktreeId
  ? path.join(userProfile, ".track-content/TrackContent/Desktop")
  : path.join(userProfile, ".track-content/worktrees", worktreeId, "TrackContent/Desktop");
const candidateWaveformPath = path.join(data, "editing-studio", "audio-cache", "edge-tts-fr-FR-VivienneMultilingualNeural-01b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7.png");
const brollFixture = ["broll-assembly", "broll-empty"].includes(studioFixture);
const syntheticBrollAssets = brollFixture || studioFixture === "chronologies";
const brollAssetsDir = path.join(data, "editing-studio", "gui-fixture", "broll-assets");
const brollVideoPath = path.join(brollAssetsDir, "plan-synthetique.mp4");
const brollImagePath = path.join(brollAssetsDir, "visuel-synthetique.png");
const brollAudioPath = path.join(brollAssetsDir, "voix-synthetique.wav");
const brollWaveformPath = path.join(brollAssetsDir, "voix-synthetique-waveform.png");
if (studioFixture === "audio-candidate") {
  const audioCacheDir = path.join(data, "editing-studio", "audio-cache");
  await mkdir(audioCacheDir, { recursive: true });
  await writeFile(candidateWaveformPath, syntheticVoiceoverWaveformPng());
}
// Deux vraies sources pour la fixture audio-mix : une nappe de 12 s que le
// canard fait descendre, et un impact de 2 s lu à partir de 0,8 s — seul un
// fichier décodé peut montrer à la fois l'onde et le recadrage de la source.
const audioMixAssetsDir = path.join(data, "editing-studio", "gui-fixture", "audio-mix-assets");
if (studioFixture === "audio-mix") {
  await mkdir(audioMixAssetsDir, { recursive: true });
  for (const [file, source] of [
    ["nappe.wav", "aevalsrc=0.55*sin(2*PI*220*t)+0.3*sin(2*PI*330*t)+0.22*sin(2*PI*880*t)*sin(2*PI*0.35*t):sample_rate=48000:duration=12"],
    ["impact.wav", "aevalsrc=exp(-3*t)*sin(2*PI*740*t):sample_rate=48000:duration=2"],
  ]) {
    const generated = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
      "-f", "lavfi", "-i", source, "-ac", "1", "-c:a", "pcm_s16le",
      path.join(audioMixAssetsDir, file)], {
      cwd, timeoutMs: 30_000, maxStdoutBytes: 256 * 1024,
      resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
    });
    if (generated.code !== 0) {
      throw new Error(`Création de la source audio-mix « ${file} » impossible : ${generated.stderr}`);
    }
  }
}
const canonicalProjectRoot = path.join(profile, "canonical-projects");
const canonicalProjectId = "00000099";
const canonicalProject = path.join(canonicalProjectRoot, canonicalProjectId);
const scriptVisualMediaPath = studioFixture === "script-visuals"
  ? path.join(canonicalProject, "fixture-visuel.png")
  : null;
await mkdir(local, { recursive: true });
await mkdir(userProfile, { recursive: true });
await mkdir(data, { recursive: true });
let brollMediaHashes = null;
if (syntheticBrollAssets) {
  await mkdir(brollAssetsDir, { recursive: true });
  const generatedVideo = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=12", "-t", "4", "-an",
    "-c:v", "libopenh264", "-b:v", "500k", "-pix_fmt", "yuv420p", brollVideoPath], {
    cwd, timeoutMs: 60_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "light", memoryMiB: 512, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (generatedVideo.code !== 0) throw new Error(`Création de la vidéo B-roll synthétique impossible : ${generatedVideo.stderr}`);
  const generatedAudio = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "16",
    "-c:a", "pcm_s16le", brollAudioPath], {
    cwd, timeoutMs: 30_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (generatedAudio.code !== 0) throw new Error(`Création de la voix B-roll synthétique impossible : ${generatedAudio.stderr}`);
  await writeFile(brollImagePath, makeVisualFixturePng());
  await writeFile(brollWaveformPath, syntheticVoiceoverWaveformPng(1400, 64));
  brollMediaHashes = {
    video: createHash("sha256").update(await readFile(brollVideoPath)).digest("hex"),
    image: createHash("sha256").update(await readFile(brollImagePath)).digest("hex"),
    audio: createHash("sha256").update(await readFile(brollAudioPath)).digest("hex"),
  };
}
if (studioFixture === "audio-candidate") {
  await mkdir(path.dirname(candidateWaveformPath), { recursive: true });
  await writeFile(candidateWaveformPath, syntheticVoiceoverWaveformPng());
}
await mkdir(canonicalProject, { recursive: true });
if (scriptVisualMediaPath) await writeFile(scriptVisualMediaPath, makeVisualFixturePng());
await writeFile(path.join(canonicalProjectRoot, "AGENTS.md"), "# Registre synthétique de diagnostic\n", "utf8");
await writeFile(path.join(canonicalProjectRoot, "Index.md"), "# Projets synthétiques\n", "utf8");
await writeFile(path.join(canonicalProject, "Info.md"), [
  "# Informations du projet synthétique",
  "",
  `- Identifiant local du dossier : \`${canonicalProjectId}\``,
  "- Titre exact du projet : `" + escapedProjectTitle + "`",
  "- Identifiant Studio (`projectId`) : `gui-fixture`",
  "",
].join("\n"), "utf8");
const additionalEnv = {
  USERPROFILE: userProfile,
  HOME: userProfile,
  LOCALAPPDATA: local,
  APPDATA: roaming,
  TRACK_CONTENT_DESKTOP_DATA_DIR: data,
  TRACK_GUI_SNAPSHOT_DESKTOP_DATA_DIR: data,
  TRACK_CONTENT_PROJECT_ROOT: canonicalProjectRoot,
  TRACK_GUI_SNAPSHOT_PROJECT_TITLE: projectTitle,
  ...(themeOverride ? { TRACK_GUI_SNAPSHOT_THEME_OVERRIDE: themeOverride } : {}),
  // Les crêtes dessinées dans un clip ne sortent que d'un fichier réellement
  // décodable, et le décodeur refuse toute source hors du dossier Desktop du
  // Studio : la fixture audio-mix pose donc ses deux waves sous `data`.
  ...(studioFixture === "audio-mix" ? { TRACK_GUI_AUDIO_MIX_ASSETS_DIR: audioMixAssetsDir } : {}),
  ...(scriptVisualMediaPath ? { TRACK_GUI_SCRIPT_VISUAL_MEDIA_PATH: scriptVisualMediaPath } : {}),
  ...(studioFixture === "audio-candidate" ? { TRACK_GUI_AUDIO_CANDIDATE_WAVEFORM_PATH: candidateWaveformPath } : {}),
  TRACK_GUI_MISSING_MEDIA_FIXTURE: studioFixture === "missing-media" ? "1" : "0",
  ...(studioFixture === "empty-workspace" ? { TRACK_GUI_STUDIO_EMPTY_WORKSPACE_FIXTURE: "1" } : {}),
  ...(brollFixture ? { TRACK_GUI_BROLL_TIMELINE_FIXTURE: "1" } : {}),
  ...(syntheticBrollAssets ? {
    TRACK_GUI_BROLL_VIDEO_PATH: brollVideoPath,
    TRACK_GUI_BROLL_VIDEO_SHA256: brollMediaHashes.video,
    TRACK_GUI_BROLL_IMAGE_PATH: brollImagePath,
    TRACK_GUI_BROLL_IMAGE_SHA256: brollMediaHashes.image,
    TRACK_GUI_BROLL_AUDIO_PATH: brollAudioPath,
    TRACK_GUI_BROLL_AUDIO_SHA256: brollMediaHashes.audio,
    TRACK_GUI_BROLL_WAVEFORM_PATH: brollWaveformPath,
  } : {}),
  TRACK_GUI_BROLL_TIMELINE_EMPTY_FIXTURE: studioFixture === "broll-empty" ? "1" : "0",
  ...(studioFixture === "motion-templates" ? { TRACK_GUI_STUDIO_MOTION_FIXTURE: "1" } : {}),
  ...(studioFixture === "motion-templates" && ["graphic", "playbook"].includes(process.env.TRACK_GUI_STUDIO_FABLE_GRID)
    ? { TRACK_GUI_STUDIO_FABLE_GRID: process.env.TRACK_GUI_STUDIO_FABLE_GRID }
    : {}),
  ...(studioFixture === "chronologies" ? { TRACK_GUI_STUDIO_CHRONOLOGY_FIXTURE: "1" } : {}),
  ...(["1", "text", "captions"].includes(process.env.TRACK_GUI_STUDIO_TEXT_PANEL_FIXTURE)
    ? { TRACK_GUI_STUDIO_TEXT_PANEL_FIXTURE: process.env.TRACK_GUI_STUDIO_TEXT_PANEL_FIXTURE }
    : {}),
  ...(studioFixture === "audio-sources" || studioFixture === "audio-mix"
    ? { TRACK_GUI_AUDIO_SOURCES_FIXTURE: "1" }
    : {}),
  ...(studioFixture === "audio-mix" ? { TRACK_GUI_AUDIO_MIX_FIXTURE: "1" } : {}),
  ...(studioFixture === "audio-candidate" ? {
    TRACK_GUI_AUDIO_CANDIDATE_FIXTURE: "1",
    TRACK_GUI_AUDIO_CANDIDATE_WAVEFORM_PATH: candidateWaveformPath,
  } : {}),
  ...(studioFixture === "audio-empty" ? { TRACK_GUI_AUDIO_EMPTY_FIXTURE: "1" } : {}),
  ...(voiceGeneratorProvider ? { TRACK_GUI_VOICE_GENERATOR_PROVIDER: voiceGeneratorProvider } : {}),
  ...(studioFixture === "script-source" || process.env.TRACK_GUI_SCRIPT_SOURCE_SNAPSHOT === "1" ? { TRACK_GUI_SCRIPT_SOURCE_SNAPSHOT: "1" } : {}),
  ...(process.env.TRACK_GUI_SCRIPT_SOURCE_COMPACT === "1" ? { TRACK_GUI_SCRIPT_SOURCE_COMPACT: "1" } : {}),
  ...(studioFixture === "script-source" && scriptSourceScenario ? { TRACK_GUI_SCRIPT_SOURCE_SCENARIO: scriptSourceScenario } : {}),
  ...(studioFixture === "script-source" && scriptSourceWidth ? { TRACK_GUI_SCRIPT_SOURCE_WIDTH: scriptSourceWidth } : {}),
  ...(process.env.TRACK_GUI_SHARE_SELECTION_FIXTURE === "1" ? { TRACK_GUI_SHARE_SELECTION_FIXTURE: "1" } : {}),
  ...(process.env.TRACK_GUI_WORK_AREA_FIXTURE === "1" ? { TRACK_GUI_WORK_AREA_FIXTURE: "1" } : {}),
  ...(process.env.TRACK_GUI_STUDIO_SELECTED_KIND ? { TRACK_GUI_STUDIO_SELECTED_KIND: process.env.TRACK_GUI_STUDIO_SELECTED_KIND } : {}),
  ...(process.env.TRACK_GUI_STUDIO_EFFECTS_FIXTURE === "1" ? { TRACK_GUI_STUDIO_EFFECTS_FIXTURE: "1" } : {}),
  ...(process.env.TRACK_GUI_STUDIO_QUIZ_FIXTURE === "1" ? { TRACK_GUI_STUDIO_QUIZ_FIXTURE: "1" } : {}),
  ...(process.env.TRACK_GUI_STUDIO_QUIZ_INSPECTOR_FIXTURE === "1" ? { TRACK_GUI_STUDIO_QUIZ_INSPECTOR_FIXTURE: "1" } : {}),
  ...(process.env.TRACK_GUI_PROJECT_PANEL === "1" ? { TRACK_GUI_PROJECT_PANEL: "1" } : {}),
  ...(studioFixture === "projects-hub" ? { TRACK_GUI_PROJECTS_HUB_FIXTURE: "1" } : {}),
  ...(studioFixture === "project-creation-format" || studioFixture === "project-creation-details"
    ? { TRACK_GUI_PROJECT_CREATION_FIXTURE: studioFixture === "project-creation-details" ? "details" : "format" }
    : {}),
  ...(studioFixture === "media-sourcing" ? { TRACK_GUI_MEDIA_SOURCING_FIXTURE: "1" } : {}),
  ...(process.env.TRACK_GUI_SNAPSHOT_DELAY_MS ? { TRACK_GUI_SNAPSHOT_DELAY_MS: process.env.TRACK_GUI_SNAPSHOT_DELAY_MS } : {}) };
// Le calcul des crêtes d'une onde est sous-traité par le worker natif au
// scheduler partagé, avec 1536 Mio et 2 threads déjà demandés : un bail parent
// plus petit refuse la demande et le clip se dessine nu. Seule audio-mix pose
// de vraies sources à décoder.
const appLease = { profile: "light", memoryMiB: 1024, cpuThreads: 1, locks: ["native-gui-diagnostic", "native:editing-studio-media"] };
if (studioFixture === "audio-mix") { appLease.memoryMiB = 2048; appLease.cpuThreads = 2; }
const run = (args, overrides = {}) => runLocalCommand(executable, args, { cwd, additionalEnv,
  resources: appLease, timeoutMs: 60_000, waitTimeoutMs: 30_000, maxStdoutBytes: 2 * 1024 * 1024,
  ...overrides });
const cleanupDiagnosticBrowserProcesses = async () => {
  const result = await runLocalCommand("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command",
    "Get-CimInstance Win32_Process -Filter \"Name = 'track-content-browser.exe'\" | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($env:TRACK_CAPTURE_DATA_ROOT) } | ForEach-Object { Stop-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }"], {
    cwd,
    additionalEnv: { TRACK_CAPTURE_DATA_ROOT: data },
    timeoutMs: 60_000,
    waitTimeoutMs: 60_000,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native-gui-diagnostic"] },
  });
  if (result.code !== 0) throw new Error("Impossible de fermer le navigateur de la fixture diagnostique isolée.");
};
const initialized = await run(["operations", "gui-fixture"]);
if (initialized.code !== 0) throw new Error(initialized.stderr);
const catalog = await run(["tools"]);
if (catalog.code !== 0) throw new Error(catalog.stderr);
const tools = JSON.parse(catalog.stdout);
const surfaces = ["home", "primary-section-open", "browser-workspace-hyperframes-studio", "browser-workspace-hyperframes-studio-primary-section-open", "work-panel-bottom", "work-panel-right", "work-panel-home-bottom", "work-panel-home-right", "work-panel-home-compact-right", "work-panel-agents-right", "work-panel-agents-bottom", "work-panel-tabs-bottom", "work-panel-tabs-right", "work-panel-tabs-compact-right", "projects", "history", "production", "production-brief", "import", "sites", "sites-media-search", "sites-browser-dock", "sites-bookmarks-dock", "sites-browser-tabs-wide-dock", "sites-browser-tabs-wide-dock-overlay", "sites-flow-dock", "settings", "settings-theme-light", "settings-theme-dark", "editing-studio", "editing-studio-theme-light", "editing-studio-theme-dark", "editing-studio-compact", "editing-studio-terminal", "editing-studio-home-panel", "editing-studio-project-picker", "editing-studio-design", "editing-studio-text-audio", "editing-studio-text-audio-compact", "editing-studio-audio", "editing-studio-audio-compact", "editing-studio-script-visuals", "editing-studio-script-visuals-compact", "editing-studio-timeline", "editing-studio-frame", "motion-templates", ...tools.modules.map((module) => module.id), ...tools.reference_pages.map((reference) => reference.id)];
surfaces.push("editing-studio-video", "editing-studio-montage-video", "editing-studio-comparison", "editing-studio-comparison-four", "editing-studio-rhythm", "editing-studio-script-visuals-research");
surfaces.push("agent-scripts", "agent-scripts-light", "agent-scripts-compact", "agent-scripts-console-dry-run", "agent-scripts-history", "agent-scripts-opentoonz", "agent-scripts-vectorize");
const requestedSurface = values.get("--surface");
if (requestedSurface && !surfaces.includes(requestedSurface)) throw new Error("Surface absente du catalogue.");
const requestedSize = values.get("--size") || "1280x820";
const supportedSizes = new Map([["980x680", [980, 680]], ["980x780", [980, 780]], ["1280x720", [1280, 720]], ["1280x820", [1280, 820]], ["1439x900", [1439, 900]], ["1440x900", [1440, 900]], ["1463x900", [1463, 900]], ["1464x900", [1464, 900]], ["1600x1000", [1600, 1000]], ["1920x1028", [1920, 1028]], ["1920x1058", [1920, 1058]], ["1920x1080", [1920, 1080]]]);
const [width, height] = supportedSizes.get(requestedSize) || [];
if (!width || !height) throw new Error("Tailles prises en charge : 980x680, 980x780, 1280x720, 1280x820, 1439x900, 1440x900, 1463x900, 1464x900, 1600x1000, 1920x1028, 1920x1058 ou 1920x1080 points egui.");
const projectState = values.get("--project-state") || "active";
if (!["active", "empty"].includes(projectState)) throw new Error("États projet pris en charge : active ou empty.");
const selectedClipKindOverride = process.env.TRACK_GUI_STUDIO_SELECTED_KIND || null;
const scriptSourceSelectedClipId = studioFixture === "script-source"
  && !["empty", "states", "stress"].includes(scriptSourceScenario || "default")
  ? "fixture-graphic"
  : null;
await mkdir(outputDir); // Never replace a previous report; validate arguments before creating it.
const databasePath = path.join(data, "track-content.db");
const db = new DatabaseSync(databasePath);
const now = Date.now();
const title = projectTitle;
db.prepare("INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?,?,1,'native',?,?)").run("gui-fixture", title, now, now);
db.prepare("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,?,?,'native',?)").run("gui-fixture", title, JSON.stringify({ media: [] }), now);
db.prepare("INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?,?,?,?,?)").run("gui-fixture", "GUI-FIXTURE-DRAFT", title, title, now);
db.prepare("INSERT OR IGNORE INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms) VALUES(?,?,?, ?,0,'missing',NULL,NULL,?,?)").run(canonicalProjectId, "gui-fixture", title, "GUI-FIXTURE-DRAFT", "gui-fixture-source", now);
db.prepare("UPDATE project_registry SET folder_id=?,title=?,draft_id=?,source_fingerprint=?,updated_at_ms=? WHERE project_id=?")
  .run(canonicalProjectId, title, "GUI-FIXTURE-DRAFT", "gui-fixture-source", now, "gui-fixture");
if (projectState === "active") {
  db.prepare("INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES('active_project_id',?,?)").run(JSON.stringify("gui-fixture"), now);
}
db.prepare("INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES('desktop_layout_v1',?,?)").run(JSON.stringify({
  schema_version: 1,
  navigation_visible: true,
  context_visible: true,
  terminal_visible: false,
  terminal_dock: "bottom",
  navigation_width: 270,
  context_width: 300,
  terminal_right_width: 500,
  terminal_height: 300,
}), now);
if (studioFixture === "review") {
  const studioRoot = path.join(data, "editing-studio");
  const mediaDir = path.join(studioRoot, "renders", "render-fixture");
  const proofDir = path.join(studioRoot, "proofs");
  await mkdir(mediaDir, { recursive: true });
  await mkdir(proofDir, { recursive: true });
  const videoPath = path.join(mediaDir, "version-1.mp4");
  const generated = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=24",
    "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "3",
    "-c:v", "libopenh264", "-b:v", "1M", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", videoPath], {
    cwd, additionalEnv, timeoutMs: 120_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "render", memoryMiB: 1024, cpuThreads: 2, locks: ["native:editing-studio-media"] },
  });
  if (generated.code !== 0) throw new Error(`Création de la vidéo synthétique impossible : ${generated.stderr}`);
  const probe = await runLocalCommand("ffprobe", ["-v", "error", "-show_streams", "-show_format", "-of", "json", videoPath], {
    cwd, additionalEnv, timeoutMs: 30_000, maxStdoutBytes: 2 * 1024 * 1024,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (probe.code !== 0) throw new Error(`Lecture des métadonnées synthétiques impossible : ${probe.stderr}`);
  const probed = JSON.parse(probe.stdout);
  const video = probed.streams.find((stream) => stream.codec_type === "video");
  if (!video || video.codec_name !== "h264") throw new Error("La fixture Studio exige un encodeur H.264 FFmpeg.");
  const ratio = (value) => value.split("/").map(Number);
  const [fpsNum, fpsDen] = ratio(video.avg_frame_rate);
  const [timeBaseNum, timeBaseDen] = ratio(video.time_base);
  const frameProbe = await runLocalCommand("ffprobe", ["-v", "error", "-select_streams", "v:0", "-show_frames",
    "-show_entries", "frame=best_effort_timestamp", "-of", "csv=p=0", videoPath], {
    cwd, additionalEnv, timeoutMs: 30_000, maxStdoutBytes: 4 * 1024 * 1024,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (frameProbe.code !== 0) throw new Error(`Index synthétique des images impossible : ${frameProbe.stderr}`);
  const framePts = frameProbe.stdout.trim().split(/\r?\n/u).map((value) => BigInt(value.trim()));
  if (!framePts.length || !fpsNum || !fpsDen || !timeBaseNum || !timeBaseDen) throw new Error("L’index FFprobe de la fixture est incomplet.");
  const frameIndex = Math.min(Math.floor(framePts.length / 3), framePts.length - 1);
  const selector = ["select=eq(n", String.fromCharCode(92), `,${frameIndex})`].join("");
  const proofPath = path.join(proofDir, `frame-${frameIndex}.png`);
  const extracted = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-i", videoPath,
    "-map", "0:v:0", "-vf", selector, "-frames:v", "1", proofPath], {
    cwd, additionalEnv, timeoutMs: 30_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (extracted.code !== 0) throw new Error(`Image de référence synthétique indisponible : ${extracted.stderr}`);
  const mediaHash = createHash("sha256").update(await readFile(videoPath)).digest("hex");
  const proofHash = createHash("sha256").update(await readFile(proofPath)).digest("hex");
  const timestampUs = Number((framePts[frameIndex] - framePts[0]) * BigInt(timeBaseNum) * 1_000_000n / BigInt(timeBaseDen));
  const durationUs = Math.max(Math.round(Number(probed.format.duration) * 1_000_000), timestampUs);
  const versionId = "version-fixture-1";
  const commentId = "comment-fixture-1";
  db.prepare("INSERT INTO studio_renders(render_id,project_id,name,created_at_ms) VALUES(?,?,?,?)").run("render-fixture", "gui-fixture", "Rendu de démonstration", now);
  db.prepare("INSERT INTO studio_versions(version_id,render_id,version_number,previous_version_id,storage_path,sha256,duration_us,width,height,frame_count,fps_num,fps_den,time_base_num,time_base_den,codec,origin,artifact_id,request_id,correction_batch_id,created_at_ms) VALUES(?, ?,1,NULL,?,?,?,?,?,?,?,?,?,?,'h264','agent',NULL,?,NULL,?)").run(versionId, "render-fixture", videoPath, mediaHash, durationUs, video.width, video.height, framePts.length, fpsNum, fpsDen, timeBaseNum, timeBaseDen, "gui-studio-fixture-v1", now);
  db.prepare("INSERT INTO studio_comments(comment_id,version_id,frame_index,pts,time_base_num,time_base_den,timestamp_us,proof_path,proof_sha256,body,status,revision,selected_for_batch,created_at_ms,updated_at_ms) VALUES(?,?,?,?,?,?,?,?,?,?,'needs_correction',1,0,?,?)").run(commentId, versionId, frameIndex, Number(framePts[frameIndex]), timeBaseNum, timeBaseDen, timestampUs, proofPath, proofHash, "Le sujet est trop proche du bord à cet instant.", now, now);
  db.prepare("INSERT INTO studio_comment_revisions(comment_id,revision,body,actor,created_at_ms) VALUES(?,1,?,'user',?)").run(commentId, "Le sujet est trop proche du bord à cet instant.", now);
  db.prepare("INSERT INTO studio_events(project_id,entity_type,entity_id,actor,event_type,payload_json,created_at_ms) VALUES('gui-fixture','version',?,'diagnostic','presented','{}',?)").run(versionId, now);
}
if (studioFixture === "composition" || studioFixture === "creative" || studioFixture === "chronologies") {
  const compositionId = "c0000000-0000-4000-8000-000000000001";
  const videoAssetId = "c0000000-0000-4000-8000-000000000002";
  const audioAssetId = "c0000000-0000-4000-8000-000000000003";
  const compositionRoot = path.join(data, "editing-studio", "gui-fixture", "compositions", compositionId, "assets");
  await mkdir(compositionRoot, { recursive: true });
  const videoPath = path.join(compositionRoot, "video-synthetique.mp4");
  const audioPath = path.join(compositionRoot, "voix-synthetique.wav");
  const waveformPath = path.join(compositionRoot, "voix-synthetique-waveform.png");
  const generatedVideo = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=24",
    "-f", "lavfi", "-i", "sine=frequency=220:sample_rate=48000", "-t", "6",
    "-c:v", "libopenh264", "-b:v", "1M", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", videoPath], {
    cwd, additionalEnv, timeoutMs: 60_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "render", memoryMiB: 1024, cpuThreads: 2, locks: ["native:editing-studio-media"] },
  });
  if (generatedVideo.code !== 0) throw new Error(`Création de la vidéo synthétique impossible : ${generatedVideo.stderr}`);
  const generatedAudio = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "6", "-c:a", "pcm_s16le", audioPath], {
    cwd, additionalEnv, timeoutMs: 30_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (generatedAudio.code !== 0) throw new Error(`Création de l’audio synthétique impossible : ${generatedAudio.stderr}`);
  const generatedWaveform = await runLocalCommand("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y",
    "-i", audioPath, "-filter_complex", "showwavespic=s=1400x96:colors=#a98bee", "-frames:v", "1", waveformPath], {
    cwd, additionalEnv, timeoutMs: 30_000, maxStdoutBytes: 256 * 1024,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: ["native:editing-studio-media"] },
  });
  if (generatedWaveform.code !== 0) throw new Error(`Création de la forme d’onde synthétique impossible : ${generatedWaveform.stderr}`);
  const videoHash = createHash("sha256").update(await readFile(videoPath)).digest("hex");
  const audioHash = createHash("sha256").update(await readFile(audioPath)).digest("hex");
  // Overlay de mix audio : même projet synthétique, plus une musique en ducking,
  // un effet et deux passages. Sans cette variable, les captures restent telles
  // qu'avant ; elle sert à voir les en-têtes de piste et la courbe d'atténuation.
  const audioMixFixture = process.env.TRACK_GUI_STUDIO_AUDIO_MIX_FIXTURE === "1";
  const voiceClipId = "c0000000-0000-4000-8000-000000000006";
  const musicAssetId = "c0000000-0000-4000-8000-000000000008";
  const musicClipId = "c0000000-0000-4000-8000-000000000009";
  const effectClipId = "c0000000-0000-4000-8000-00000000000a";
  const ducking = { voice_clip_ids: [voiceClipId], target_gain: 0.28, attack_us: 120_000, release_us: 350_000 };
  const composition = {
    schema_version: 1,
    composition_id: compositionId,
    project_id: "gui-fixture",
    revision: 1,
    name: studioFixture === "chronologies" ? "Chronologie 01" : "Composition de démonstration",
    width: 1920,
    height: 1080,
    fps_num: 30,
    fps_den: 1,
    assets: [
      { asset_id: videoAssetId, kind: "video", name: "Plan de démonstration", path: videoPath,
        sha256: videoHash, duration_us: 6_000_000, width: 640, height: 360, fps_num: 24, fps_den: 1, waveform_path: null },
      { asset_id: audioAssetId, kind: "audio", name: "Voix off de démonstration", path: audioPath,
        sha256: audioHash, duration_us: 6_000_000, width: 0, height: 0, fps_num: 0, fps_den: 1, waveform_path: waveformPath },
      ...(audioMixFixture ? [
        { asset_id: musicAssetId, kind: "audio", name: "Nappe musicale de démonstration", path: audioPath,
          sha256: audioHash, duration_us: 6_000_000, width: 0, height: 0, fps_num: 0, fps_den: 1, waveform_path: waveformPath },
      ] : []),
    ],
    video_clips: studioFixture === "chronologies" ? [] : [{ clip_id: "c0000000-0000-4000-8000-000000000004", asset_id: videoAssetId,
      start_us: 0, source_in_us: 0, duration_us: 6_000_000 }],
    text_clips: studioFixture === "chronologies" ? [] : [{ clip_id: "c0000000-0000-4000-8000-000000000005", start_us: 250_000, duration_us: 4_000_000,
      text: "Un montage se construit dans le temps", font_size_px: 78, color_hex: "#F2E8D8",
      x_percent: 50, y_percent: 42, alignment: "center", bold: true }],
    audio_clips: studioFixture === "chronologies" ? [] : [{ clip_id: "c0000000-0000-4000-8000-000000000006", asset_id: audioAssetId, kind: "voiceover",
      start_us: 0, source_in_us: 0, duration_us: 6_000_000, gain: 1, fade_in_us: 250_000, fade_out_us: 500_000,
      narration_text: "Voix de démonstration issue d’un signal audio synthétique." },
      ...(audioMixFixture ? [
        { clip_id: musicClipId, asset_id: musicAssetId, kind: "music", start_us: 0, source_in_us: 500_000,
          duration_us: 5_500_000, gain: 0.8, fade_in_us: 400_000, fade_out_us: 600_000, narration_text: "" },
        { clip_id: effectClipId, asset_id: musicAssetId, kind: "effect", start_us: 2_000_000, source_in_us: 1_000_000,
          duration_us: 2_500_000, gain: 1.15, fade_in_us: 0, fade_out_us: 250_000, narration_text: "" },
      ] : [])],
    ...(studioFixture === "creative" ? {
      text_audio: {
        script: "Expérience Mirinda. La réaction en temps réel. Le résultat est surprenant.",
        script_revision: 1,
        passages: [],
        treatments: [{ clip_id: "c0000000-0000-4000-8000-000000000005", role: "graphic", font_family: "Aptos", font_weight: 800 }],
        decorations: [],
        animations: [{ animation_id: "creative-animation", clip_id: "c0000000-0000-4000-8000-000000000005", target: "block", recipe: "slide", keys: [] }],
        audio: [{ clip_id: "c0000000-0000-4000-8000-000000000006", envelope: [], anchor: { kind: "time", passage_id: null, token_id: null, event: "playhead", time_us: 0, offset_us: 0 }, ducking: null }],
        reviews: [],
        creative: { intention: "Présenter la réaction en trois temps avec un habillage vif et lisible.", pack_id: null, constraints: ["Conserver la voix au premier plan", "Garder les textes lisibles sur mobile"], cost_profile: "balanced" },
        motion_elements: [
          { element_id: "creative-frame", label: "Cadre résultat", anchor: { kind: "time", clip_id: null, passage_id: null, token_id: null, start_us: 3_000_000, end_us: 6_000_000, offset_us: 0 }, style: { kind: "frame", color_hex: "#F0AB28", width_px: 4, padding_px: 12, radius_px: 10, fill_color_hex: null }, x_percent: 50, y_percent: 65, keys: [], note: "Accent final" },
          { element_id: "creative-badge", label: "Badge réaction", anchor: { kind: "time", clip_id: null, passage_id: null, token_id: null, start_us: 1_000_000, end_us: 4_000_000, offset_us: 0 }, style: { kind: "badge", text: "EN DIRECT", color_hex: "#A45CEB", text_color_hex: "#FFFFFF", font_size_px: 22, padding_px: 8, radius_px: 8, corner: "top_right" }, x_percent: 78, y_percent: 20, keys: [], note: "" },
          { element_id: "creative-list", label: "Étapes", anchor: { kind: "time", clip_id: null, passage_id: null, token_id: null, start_us: 0, end_us: 4_000_000, offset_us: 0 }, style: { kind: "checklist", items: [{ text: "Préparation", done: true }, { text: "Réaction", done: true }, { text: "Résultat", done: false }], marker: "check", text_color_hex: "#FFFFFF", font_size_px: 18, row_gap_px: 7 }, x_percent: 72, y_percent: 46, keys: [], note: "" },
          { element_id: "creative-depth", label: "Texte résultat", anchor: { kind: "time", clip_id: null, passage_id: null, token_id: null, start_us: 4_000_000, end_us: 6_000_000, offset_us: 0 }, style: { kind: "depth_text", text: "SURPRENANT", font_size_px: 48, color_hex: "#FFFFFF", extrusion_color_hex: "#A45CEB", depth_px: 8, rotation_x_deg: 4, rotation_y_deg: -6, perspective_px: 900 }, x_percent: 50, y_percent: 82, keys: [], note: "" },
          { element_id: "creative-accent", label: "Accent lumineux", anchor: { kind: "time", clip_id: null, passage_id: null, token_id: null, start_us: 1_000_000, end_us: 3_000_000, offset_us: 0 }, style: { kind: "accent", shape: "line", color_hex: "#F0AB28", thickness_px: 4, length_percent: 16 }, x_percent: 84, y_percent: 16, keys: [], note: "" },
        ],
      },
    } : audioMixFixture ? {
      text_audio: {
        script: "Un montage se construit dans le temps, puis s'affine piste par piste.",
        script_revision: 1,
        passages: [
          { passage_id: "passage-a", text: "Un montage se construit dans le temps", script_start_char: 0, script_end_char: 33,
            start_us: 0, end_us: 2_600_000, timing_source: "estimated", intent: "Annonce", accents: [], placement_notes: "" },
          { passage_id: "passage-b", text: "puis s'affine piste par piste", script_start_char: 35, script_end_char: 64,
            start_us: 3_000_000, end_us: 5_600_000, timing_source: "estimated", intent: "Détail", accents: [], placement_notes: "" },
        ],
        treatments: [],
        decorations: [],
        animations: [],
        audio: [
          { clip_id: voiceClipId, envelope: [{ time_us: 1_500_000, gain: 1.3 }, { time_us: 4_000_000, gain: 0.7 }],
            anchor: null, ducking: null, muted: false, solo: false, locked: false },
          { clip_id: musicClipId, envelope: [], anchor: null, ducking, muted: false, solo: false, locked: false },
          { clip_id: effectClipId, envelope: [], anchor: null, ducking, muted: false, solo: false, locked: false },
        ],
        reviews: [],
      },
    } : {}),
    created_at_ms: now,
    updated_at_ms: now,
  };
  db.prepare("INSERT INTO studio_compositions(composition_id,project_id,revision,payload_json,created_at_ms,updated_at_ms) VALUES(?,?,?,?,?,?)")
    .run(compositionId, "gui-fixture", 1, JSON.stringify(composition), now, now);

  if (studioFixture === "chronologies") {
    for (let index = 2; index <= 12; index += 1) {
      const createdAt = now + index;
      const chronologyId = `c0000000-0000-4000-8000-${String(index).padStart(12, "0")}`;
      const chronology = {
        ...composition,
        composition_id: chronologyId,
        revision: 1,
        name: index === 12
          ? "Version finale — chronologie de validation particulièrement longue"
          : `Chronologie ${String(index).padStart(2, "0")}`,
        created_at_ms: createdAt,
        updated_at_ms: createdAt,
      };
      db.prepare("INSERT INTO studio_compositions(composition_id,project_id,revision,payload_json,created_at_ms,updated_at_ms) VALUES(?,?,?,?,?,?)")
        .run(chronologyId, "gui-fixture", 1, JSON.stringify(chronology), createdAt, createdAt);
    }
  }

  if (studioFixture === "creative") {
    const textClip = (clipId, text, yPercent) => ({
      clip_id: clipId,
      track_id: "track-1",
      start_us: 500_000,
      duration_us: 2_500_000,
      text,
      font_size_px: 64,
      color_hex: "#FFFFFF",
      x_percent: 50,
      y_percent: yPercent,
      alignment: "center",
      bold: true,
    });
    const previewStatus = ["pending", "rendering", "failed"];
    const proposalLabels = ["Dynamique", "Épurée", "Cinématique"];
    const proposalSet = {
      schema_version: 1,
      set_id: "creative-fixture-set",
      project_id: "gui-fixture",
      composition_id: compositionId,
      created_at_ms: now,
      status: "active",
      proposals: proposalLabels.map((label, index) => ({
        proposal_id: `creative-fixture-${String.fromCharCode(97 + index)}`,
        label,
        engine: index === 2 ? "hyperframes" : "pixi_webcodecs",
        intention: ["Entrée vive, accents courts et checklist rythmée.", "Lecture claire avec peu d’éléments à l’écran.", "Mise en scène plus profonde pour souligner le résultat."][index],
        explanation: "Variante synthétique pour contrôler l’affichage des propositions dans le diagnostic visuel.",
        base_revision: 1,
        operations: [{ action: "add_text_clip", clip: textClip(`creative-fixture-title-${index}`, label, 22 + index * 8), treatment: null }],
        previews: [{ run_id: `creative-fixture-run-${index}`, status: previewStatus[index], start_us: 0, end_us: 6_000_000, error: index === 2 ? "Échec synthétique de fixture — aucun MP4 fourni." : null }],
      })),
    };
    db.prepare("INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES(?,?,?)")
      .run(`creative-proposals:set:${proposalSet.set_id}`, JSON.stringify(JSON.stringify(proposalSet)), now);
    db.prepare("INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES(?,?,?)")
      .run(`creative-proposals:active:gui-fixture:${compositionId}`, JSON.stringify(proposalSet.set_id), now);
  }
}
db.close();
const snapshots = [];
const manifestPath = path.join(outputDir, "snapshots.json");
const quizFixture = process.env.TRACK_GUI_STUDIO_QUIZ_FIXTURE === "1";
const manifest = { schemaVersion: 1, purpose: "native-read-only-framebuffer-diagnostics", executable,
  requestedViewportPoints: { width, height },
  projectState, projectTitle,
  scriptSourceScenario: studioFixture === "script-source" ? scriptSourceScenario || "default" : null,
  scriptSourceWidthOverridePoints: studioFixture === "script-source" && scriptSourceWidth ? Number(scriptSourceWidth) : null,
  selectedClipKind: selectedClipKindOverride,
  selectedClipKindOverride,
  scriptSourceSelectedClipId,
  studioQuizFixture: quizFixture,
  comparisonVisibleSlots: values.get("--surface") === "editing-studio-comparison-four" ? 4 : values.get("--surface") === "editing-studio-comparison" ? 1 : null,
  themeOverride: themeOverride || null,
  executableSha256: createHash("sha256").update(await readFile(executable)).digest("hex"), profile,
  buildFeature: "gui-diagnostics", releasePackageTested: false,
  fixture: studioFixture === "empty-workspace"
    ? "synthetic project opened on empty Montage vidéo or Visuels workspace; no composition or script-visual document injected; no saved user data"
    : studioFixture === "audio-empty"
    ? "active blank audio composition with no video, text, audio clips, or passages; synthetic data only"
    : studioFixture === "audio-candidate"
      ? "synthetic selected Edge TTS candidate with provenance and waveform on the Voice track; no generated or user media"
      : studioFixture === "script-source"
        ? `synthetic-script-source-panel-scenario-${scriptSourceScenario || "default"}; no saved user project data`
        : studioFixture === "script-visuals"
          ? "synthetic-in-memory-script-visuals-document-and-independent-timeline; generated PNG in temporary profile; no user script, media, or composition data"
          : studioFixture === "review"
            ? "synthetic-project-with-generated-h264-aac-video-and-frame-review"
            : studioFixture === "composition"
              ? quizFixture
                ? "synthetic-project-with-native-QuizClip-selected-in-the-montage-inspector"
                : process.env.TRACK_GUI_STUDIO_AUDIO_MIX_FIXTURE === "1"
                  ? "synthetic-project-with-persisted-composition-and-generated-voiceover-plus-music-effects-ducking-and-passages"
                  : "synthetic-project-with-persisted-composition-and-generated-voiceover"
              : studioFixture === "creative"
                ? "synthetic-composition-with-pending-rendering-and-failed-creative-proposals; no previews completed"
                : studioFixture === "chronologies"
                  ? "synthetic twelve-chronology montage with long final name; no user projects or media"
                : studioFixture === "missing-media"
                  ? "synthetic-composition-with-missing-media; no user files"
                  : studioFixture === "broll-assembly"
                    ? "synthetic B-roll timeline with generated video, image, voice, and waveform; no user files"
                    : studioFixture === "broll-empty"
                      ? "synthetic B-roll empty state with generated project media and no selected sources; no user files"
                  : studioFixture === "projects-hub"
                    ? "synthetic Hub Projets: four active registry rows plus one archived, held in memory only; no canonical project/ or CapCut read, no identity write"
                    : ["project-creation-format", "project-creation-details"].includes(studioFixture)
                      ? `synthetic two-step creation modal opened on the ${studioFixture === "project-creation-details" ? "title" : "format"} step; no dossier manager launched and no project created`
                      : studioFixture === "media-sourcing"
                        ? "synthetic Pixabay result list with placeholder hub paths; no API key read, no network call, nothing inserted into the timeline"
                        : "synthetic-project-with-no-media-or-real-draft", studioFixture,
  humanApprovalTested: false, actionParityTested: false, visualInspectionComplete: false, snapshots };
for (const surface of requestedSurface ? [requestedSurface] : surfaces) {
  const destination = path.join(outputDir, `${surface}.png`);
  console.log(`Capture native : ${surface}`);
  let result;
  try {
    result = await run(["--gui-snapshot", surface, destination, String(width), String(height)], {
      stdio: ["ignore", "inherit", "inherit"],
      additionalEnv: { ...additionalEnv, TRACK_GUI_SNAPSHOT_SURFACE: surface },
    });
  } finally {
    await cleanupDiagnosticBrowserProcesses();
  }
  if (result.code !== 0) {
    throw new Error(`Capture ${surface} échouée (${result.code}) :\n${result.stderr || result.stdout || `code ${result.code} sans diagnostic.`}`);
  }
  const bytes = await readFile(destination);
  if (!bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))) throw new Error("Signature PNG absente.");
  if (bytes.readUInt32BE(16) < 980 || bytes.readUInt32BE(20) < 680) throw new Error("Viewport natif trop petit.");
  snapshots.push({ surface, path: destination, sha256: createHash("sha256").update(bytes).digest("hex"),
    width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) });
  await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
}
const checked = new DatabaseSync(databasePath, { readOnly: true });
if (checked.prepare("SELECT count(*) AS count FROM runs").get().count !== 0
  || checked.prepare("SELECT count(*) AS count FROM tasks").get().count !== 0
  || checked.prepare("SELECT current_revision FROM projects WHERE project_id='gui-fixture'").get().current_revision !== 1) {
  throw new Error("Le diagnostic a lancé un plan ou modifié la révision de la fixture.");
}
checked.close();
manifest.fixtureRevisionUnchanged = true;
manifest.agentPlansOrHumanDecisionsCreated = false;
await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(JSON.stringify({ schemaVersion: 1, snapshots: snapshots.length, profile, manifestPath,
  fixtureRevisionUnchanged: true, actionParityTested: false, releasePackageTested: false }));
