import { createHash, randomUUID } from "node:crypto";
import { mkdir, mkdtemp, readFile, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { runLocalCommand } from "../../../tools/local-process.mjs";

const repo = "C:\\Users\\kevin\\Allproject\\track_content";
const native = path.join(repo, "native", "track-content-desktop");
const executable = path.join(native, "target", "agent-updates", "4c38a42849c192b44b2ba01380a5927b7c7826f8baed01d6b935fe48afd47cd7", "track-content-desktop.exe");
const artifactRoot = path.join(repo, "design", "native-desktop-mockups", "studio-rebuild-2026-10-13");
const fixtureRoot = path.join(artifactRoot, "fixtures");
const outputDir = path.join(repo, "design", "native-desktop-mockups", "studio-design-board-left-modal-2026-10-14", "post-build-wide-grid-v1");
const profile = await mkdtemp(path.join(os.tmpdir(), "track-native-studio-board-"));
const local = path.join(profile, "LocalAppData");
const data = path.join(local, "TrackContent", "Desktop");
const projectRoot = path.join(profile, "project");
const projectFolder = path.join(projectRoot, "00000099");
await mkdir(data, { recursive: true });
await mkdir(projectFolder, { recursive: true });
await mkdir(outputDir, { recursive: true });
await writeFile(path.join(projectRoot, "AGENTS.md"), "# Synthetic design capture fixture\n", "utf8");
await writeFile(path.join(projectRoot, "Index.md"), "# Synthetic design capture fixture\n", "utf8");
await writeFile(path.join(projectFolder, "Info.md"), [
  "- Identifiant local du dossier : `00000099`",
  "- Titre exact du projet : `Diagnostic natif — fixture synthétique`",
  "- Identifiant Studio (`projectId`) : `gui-fixture`",
  "",
].join("\n"), "utf8");

const additionalEnv = {
  LOCALAPPDATA: local,
  APPDATA: path.join(profile, "Roaming"),
  TRACK_CONTENT_DESKTOP_DATA_DIR: data,
  TRACK_CONTENT_PROJECT_ROOT: projectRoot,
  TRACK_GUI_SNAPSHOT_DELAY_MS: "15000",
};
const run = (args, timeoutMs = 60_000) => runLocalCommand(executable, args, {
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

requireSuccess(await run(["operations", "gui-fixture"]), "Initialisation du profil synthétique impossible");
const db = new DatabaseSync(path.join(data, "track-content.db"));
const now = Date.now();
const title = "Diagnostic natif — fixture synthétique";
db.prepare("INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?,?,1,'native',?,?)")
  .run("gui-fixture", title, now, now);
db.prepare("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,?,?,'native',?)")
  .run("gui-fixture", title, JSON.stringify({ media: [] }), now);
db.prepare("INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?,?,?,?,?)")
  .run("gui-fixture", "GUI-FIXTURE-DRAFT", title, title, now);
db.prepare("INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms) VALUES(?,?,?, ?,0,'missing',NULL,NULL,?,?)")
  .run("00000099", "gui-fixture", title, "GUI-FIXTURE-DRAFT", "synthetic-design-fixture", now);
db.prepare("INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES('active_project_id',?,?)")
  .run(JSON.stringify("gui-fixture"), now);
db.close();

const scenes = [
  { scene_id: "00000000-0000-4000-8000-000000000001", sequence: 1, title: "Ouverture" },
  { scene_id: "00000000-0000-4000-8000-000000000002", sequence: 2, title: "Le déclic" },
  { scene_id: "00000000-0000-4000-8000-000000000003", sequence: 3, title: "Rituel" },
];
const planPath = path.join(profile, "design-plan.json");
await writeFile(planPath, JSON.stringify({
  schema_version: 1,
  request_id: randomUUID(),
  project_id: "gui-fixture",
  expected_board_revision: 0,
  agent_id: "mockup-render",
  scenes,
}), "utf8");
let plan;
plan = JSON.parse(requireSuccess(await run(["editing-studio", "design", "plan", planPath]), "Création de la planche synthétique impossible")).plan;
let boardRevision = plan.board_revision;
const presentations = [
  { scene: 0, order: 1, image: 1, title: "L’éveil", intent: "Montrer l’effort comme un choix quotidien, avant l’élan.", rationale: "Aube froide et accent chaud : discipline et espoir.", motion: "Le sujet démarre; raccord par match cut vers le rituel." },
  { scene: 0, order: 2, image: 2, title: "Plan serré", intent: "Faire sentir le prix du choix.", rationale: "Le contraste garde le geste lisible.", motion: "Approche lente puis coupe sur le mouvement." },
  { scene: 0, order: 3, image: 3, title: "Le choix", intent: "Rendre la décision visible.", rationale: "Une palette froide isole le sujet.", motion: "Le plan bascule vers l’action suivante." },
  { scene: 0, order: 4, image: 4, title: "Dernière répétition", intent: "Ancrer le rituel avant la résolution.", rationale: "Le cadre respire autour du mouvement.", motion: "Le regard prépare le raccord final." },
  { scene: 0, order: 5, image: 1, title: "Le départ", intent: "Donner une impulsion au premier geste.", rationale: "La lumière franche distingue le mouvement.", motion: "Une coupe accompagne le déplacement." },
  { scene: 0, order: 6, image: 2, title: "Le retour", intent: "Fermer la boucle de la scène.", rationale: "Le cadre reprend le motif initial.", motion: "Le raccord prépare la scène suivante." },
  { scene: 1, order: 1, image: 3, title: "Un autre rythme", intent: "Rendre la décision visible.", rationale: "Une palette froide isole le sujet.", motion: "Le plan bascule vers l’action suivante." },
  { scene: 2, order: 1, image: 4, title: "Dernière répétition", intent: "Ancrer le rituel avant la résolution.", rationale: "Le cadre respire autour du mouvement.", motion: "Le regard prépare le raccord final." },
];
for (const item of presentations) {
  const sourcePath = path.join(fixtureRoot, `styleframe-0${item.image}.png`);
  const bytes = await readFile(sourcePath);
  const requestPath = path.join(profile, `design-present-${item.image}.json`);
  await writeFile(requestPath, JSON.stringify({
    schema_version: 1,
    request_id: randomUUID(),
    project_id: "gui-fixture",
    scene_id: scenes[item.scene].scene_id,
    scene_order: scenes[item.scene].sequence,
    scene_title: scenes[item.scene].title,
    frame_order: item.order,
    expected_board_revision: boardRevision,
    source_path: sourcePath,
    sha256: createHash("sha256").update(bytes).digest("hex"),
    intent: item.intent,
    visual_rationale: item.rationale,
    motion_plan: item.motion,
    origin: "agent",
    agent_id: "mockup-render",
  }), "utf8");
  const receipt = JSON.parse(requireSuccess(
    await run(["editing-studio", "design", "present", requestPath]),
    `Présentation synthétique de la frame ${item.image} impossible`,
  )).receipt;
  boardRevision = receipt.board_revision;
}

const requestedCaptures = [
  { surface: "editing-studio-design", file: "board-1600x1000.png", width: 1600, height: 1000 },
  { surface: "editing-studio-design", file: "board-980x680.png", width: 980, height: 680 },
  { surface: "editing-studio-frame", file: "frame-1600x1000.png", width: 1600, height: 1000 },
  { surface: "editing-studio-library", file: "library-drawer-980x680.png", width: 980, height: 680 },
];
const captures = [];
for (const requested of requestedCaptures) {
  const imagePath = path.join(outputDir, requested.file);
  const capture = requireSuccess(await run([
    "--gui-snapshot", requested.surface, imagePath,
    String(requested.width), String(requested.height),
  ], 90_000), `Capture synthétique ${requested.surface} impossible`);
  const imageBytes = await readFile(imagePath);
  if (!imageBytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))) {
    throw new Error(`La capture synthétique ${requested.surface} n’est pas un PNG valide.`);
  }
  captures.push({
    surface: requested.surface,
    path: imagePath,
    sha256: createHash("sha256").update(imageBytes).digest("hex"),
    width: imageBytes.readUInt32BE(16),
    height: imageBytes.readUInt32BE(20),
    commandOutput: capture.trim(),
  });
}
const manifest = {
  schemaVersion: 1,
  purpose: "native-read-only-framebuffer-diagnostic",
  executable,
  profile,
  buildFeature: "gui-diagnostics",
  syntheticOnly: true,
  productionDataRead: false,
  userDecisionsCreated: false,
  captures,
  visualInspectionComplete: false,
};
await writeFile(path.join(outputDir, "snapshots.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(JSON.stringify({ captures: captures.length, profile, boardRevision, manifest: path.join(outputDir, "snapshots.json") }));
