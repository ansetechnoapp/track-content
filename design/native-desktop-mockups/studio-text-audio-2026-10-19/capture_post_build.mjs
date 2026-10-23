import { createHash, randomUUID } from "node:crypto";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import { DatabaseSync } from "node:sqlite";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { runLocalCommand } from "../../../tools/local-process.mjs";

const directory = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(directory, "../../..");
const native = path.join(repo, "native", "track-content-desktop");
const fixtureRoot = path.join(
  repo,
  "design",
  "native-desktop-mockups",
  "studio-design-board-12-frames-per-scene-2026-10-18",
  "fixtures",
);
const outputDir = path.join(directory, "post-build-final-v4");
const executable = JSON.parse(
  await readFile(path.join(native, "target", "agent-updates", "latest.json"), "utf8"),
).executable;
const profile = await mkdtemp(path.join(os.tmpdir(), "track-native-studio-text-audio-"));
const local = path.join(profile, "LocalAppData");
const data = path.join(local, "TrackContent", "Desktop");
const projectRoot = path.join(profile, "project");
const projectFolder = path.join(projectRoot, "00000099");
await mkdir(data, { recursive: true });
await mkdir(projectFolder, { recursive: true });
await mkdir(outputDir, { recursive: true });
await writeFile(path.join(projectRoot, "AGENTS.md"), "# Synthetic UI capture fixture\n", "utf8");
await writeFile(path.join(projectRoot, "Index.md"), "# Synthetic UI capture fixture\n", "utf8");
await writeFile(
  path.join(projectFolder, "Info.md"),
  [
    "- Identifiant local du dossier : `00000099`",
    "- Titre exact du projet : `Diagnostic natif — fixture synthétique`",
    "- Identifiant Studio (`projectId`) : `gui-fixture`",
    "",
  ].join("\n"),
  "utf8",
);

const additionalEnv = {
  LOCALAPPDATA: local,
  APPDATA: path.join(profile, "Roaming"),
  TRACK_CONTENT_DESKTOP_DATA_DIR: data,
  TRACK_CONTENT_PROJECT_ROOT: projectRoot,
  TRACK_GUI_SNAPSHOT_DELAY_MS: "30000",
};
const run = (args, timeoutMs = 90_000) =>
  runLocalCommand(executable, args, {
    cwd: native,
    additionalEnv,
    resources: {
      profile: "light",
      memoryMiB: 1024,
      cpuThreads: 1,
      locks: ["native-gui-diagnostic", "native:editing-studio-media"],
    },
    timeoutMs,
    maxStdoutBytes: 2 * 1024 * 1024,
    maxStderrBytes: 2 * 1024 * 1024,
  });
const requireSuccess = (result, label) => {
  if (result.code !== 0) throw new Error(`${label} : ${result.stderr || result.stdout}`);
  return result.stdout;
};

requireSuccess(await run(["operations", "gui-fixture"]), "Profil synthétique impossible à initialiser");
const db = new DatabaseSync(path.join(data, "track-content.db"));
const now = Date.now();
const title = "Diagnostic natif — fixture synthétique";
db.prepare(
  "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?,?,1,'native',?,?)",
).run("gui-fixture", title, now, now);
db.prepare(
  "INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,?,?,'native',?)",
).run("gui-fixture", title, JSON.stringify({ media: [] }), now);
db.prepare(
  "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?,?,?,?,?)",
).run("gui-fixture", "GUI-FIXTURE-DRAFT", title, title, now);
db.prepare(
  "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms) VALUES(?,?,?, ?,0,'missing',NULL,NULL,?,?)",
).run("00000099", "gui-fixture", title, "GUI-FIXTURE-DRAFT", "synthetic-ui-capture", now);
db.prepare("INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES('active_project_id',?,?)")
  .run(JSON.stringify("gui-fixture"), now);
db.close();

const scene = {
  scene_id: "00000000-0000-4000-8000-000000000001",
  sequence: 1,
  title: "Ouverture",
};
const planPath = path.join(profile, "design-plan.json");
await writeFile(
  planPath,
  JSON.stringify({
    schema_version: 1,
    request_id: randomUUID(),
    project_id: "gui-fixture",
    expected_board_revision: 0,
    agent_id: "text-audio-capture",
    scenes: [scene],
  }),
  "utf8",
);
const planResult = JSON.parse(
  requireSuccess(
    await run(["editing-studio", "design", "plan", planPath]),
    "Plan de frame synthétique impossible à créer",
  ),
).plan;
const sourcePath = path.join(fixtureRoot, "frame-01.png");
const sourceBytes = await readFile(sourcePath);
const presentationPath = path.join(profile, "design-present.json");
await writeFile(
  presentationPath,
  JSON.stringify({
    schema_version: 1,
    request_id: randomUUID(),
    project_id: "gui-fixture",
    scene_id: scene.scene_id,
    scene_order: scene.sequence,
    scene_title: scene.title,
    frame_order: 1,
    expected_board_revision: planResult.board_revision,
    source_path: sourcePath,
    sha256: createHash("sha256").update(sourceBytes).digest("hex"),
    intent: "Image de revue synthétique pour contrôler le panneau Frame sélectionnée.",
    visual_rationale: "Fixture locale sans lien avec un projet de production.",
    motion_plan: "Capture visuelle uniquement.",
    origin: "agent",
    agent_id: "text-audio-capture",
  }),
  "utf8",
);
requireSuccess(
  await run(["editing-studio", "design", "present", presentationPath]),
  "Frame synthétique impossible à présenter",
);

const requestedCaptures = [
  { surface: "editing-studio-text-audio", file: "text-audio-1920x1028.png", width: 1920, height: 1028 },
  { surface: "editing-studio-text-audio", file: "text-audio-980x780.png", width: 980, height: 780 },
  { surface: "editing-studio-frame", file: "frame-selected-1920x1028.png", width: 1920, height: 1028 },
  { surface: "editing-studio-frame", file: "frame-selected-980x780.png", width: 980, height: 780 },
];
const captures = [];
for (const requested of requestedCaptures) {
  const imagePath = path.join(outputDir, requested.file);
  const result = requireSuccess(
    await run([
      "--gui-snapshot",
      requested.surface,
      imagePath,
      String(requested.width),
      String(requested.height),
    ]),
    `Capture ${requested.surface} impossible`,
  );
  const bytes = await readFile(imagePath);
  if (!bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))) {
    throw new Error(`La capture ${requested.surface} n’est pas un PNG valide.`);
  }
  captures.push({
    surface: requested.surface,
    path: imagePath,
    sha256: createHash("sha256").update(bytes).digest("hex"),
    width: bytes.readUInt32BE(16),
    height: bytes.readUInt32BE(20),
    commandOutput: result.trim(),
  });
}

const manifest = {
  schemaVersion: 1,
  purpose: "native-read-only-framebuffer-diagnostic",
  executable,
  profile,
  syntheticOnly: true,
  productionDataRead: false,
  userDecisionsCreated: false,
  captures,
  visualInspectionComplete: false,
};
await writeFile(path.join(outputDir, "snapshots.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(JSON.stringify({ captures: captures.length, profile, outputDir }));
