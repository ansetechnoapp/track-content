import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { runLocalCommand } from "../../../tools/local-process.mjs";

const values = new Map();
for (let index = 2; index < process.argv.length; index += 2) {
  const key = process.argv[index];
  if (!["--executable", "--output-dir", "--working-dir", "--surface", "--size", "--project-state"].includes(key) || values.has(key) || !process.argv[index + 1]) {
    throw new Error("Arguments fermés : --executable, --output-dir, --working-dir, et éventuellement --surface/--size/--project-state.");
  }
  values.set(key, process.argv[index + 1]);
}
const executable = values.get("--executable");
const outputDir = values.get("--output-dir");
const cwd = values.get("--working-dir");
if (![executable, outputDir, cwd].every((value) => value && path.isAbsolute(value))) throw new Error("Trois chemins absolus sont requis.");
if (!/^(?:track-content-desktop|TrackContentDesktop)\.exe$/iu.test(path.basename(executable))) throw new Error("Binaire Desktop attendu.");
await stat(executable);
await stat(cwd);
await mkdir(outputDir); // Never replace a previous report.
const profile = await mkdtemp(path.join(os.tmpdir(), "track-native-gui-test-"));
const local = path.join(profile, "LocalAppData");
const data = path.join(local, "TrackContent/Desktop");
await mkdir(data, { recursive: true });
const additionalEnv = { LOCALAPPDATA: local, APPDATA: path.join(profile, "Roaming"), TRACK_CONTENT_DESKTOP_DATA_DIR: data };
const run = (args) => runLocalCommand(executable, args, { cwd, additionalEnv,
  resources: { memoryMiB: 1024, cpuThreads: 1, locks: ["native-gui-diagnostic"] }, timeoutMs: 60_000, maxStdoutBytes: 2 * 1024 * 1024 });
const initialized = await run(["operations", "gui-fixture"]);
if (initialized.code !== 0) throw new Error(initialized.stderr);
const catalog = await run(["tools"]);
if (catalog.code !== 0) throw new Error(catalog.stderr);
const tools = JSON.parse(catalog.stdout);
const surfaces = ["home", "projects", "history", "production", "production-brief", "import", "sites", "settings", "tools", "tools-recovery", "tools-terminal", "motion-templates", ...tools.modules.map((module) => module.id), ...tools.reference_pages.map((reference) => reference.id)];
const requestedSurface = values.get("--surface");
if (requestedSurface && !surfaces.includes(requestedSurface)) throw new Error("Surface absente du catalogue.");
const requestedSize = values.get("--size") || "1280x820";
const supportedSizes = new Map([["980x680", [980, 680]], ["1280x820", [1280, 820]], ["1600x1000", [1600, 1000]]]);
const [width, height] = supportedSizes.get(requestedSize) || [];
if (!width || !height) throw new Error("Tailles prises en charge : 980x680, 1280x820 ou 1600x1000 points egui.");
const projectState = values.get("--project-state") || "active";
if (!["active", "empty"].includes(projectState)) throw new Error("États projet pris en charge : active ou empty.");
const databasePath = path.join(data, "track-content.db");
const db = new DatabaseSync(databasePath);
const now = Date.now();
const title = "Diagnostic natif — fixture synthétique";
db.prepare("INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?,?,1,'native',?,?)").run("gui-fixture", title, now, now);
db.prepare("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,?,?,'native',?)").run("gui-fixture", title, JSON.stringify({ media: [] }), now);
db.prepare("INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?,?,?,?,?)").run("gui-fixture", "GUI-FIXTURE-DRAFT", title, title, now);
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
db.close();
const snapshots = [];
const manifestPath = path.join(outputDir, "snapshots.json");
const manifest = { schemaVersion: 1, purpose: "native-read-only-framebuffer-diagnostics", executable,
  requestedViewportPoints: { width, height },
  projectState,
  executableSha256: createHash("sha256").update(await readFile(executable)).digest("hex"), profile,
  buildFeature: "gui-diagnostics", releasePackageTested: false, fixture: "synthetic-project-with-no-media-or-real-draft",
  humanApprovalTested: false, actionParityTested: false, visualInspectionComplete: false, snapshots };
for (const surface of requestedSurface ? [requestedSurface] : surfaces) {
  const destination = path.join(outputDir, `${surface}.png`);
  console.log(`Capture native : ${surface}`);
  const result = await run(["--gui-snapshot", surface, destination, String(width), String(height)]);
  if (result.code !== 0) throw new Error(`Capture ${surface} échouée : ${result.stderr}`);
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
