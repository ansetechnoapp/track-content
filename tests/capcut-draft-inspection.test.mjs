import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import {
  fingerprintTimelineFiles,
  inspectCapcutDraft,
  inspectCapcutMediaCatalog,
  inspectDraftMedia,
  normalizeContentOrigin,
  timelineFiles,
} from "../tools/capcut-draft-inspection.mjs";
import { desktopDataRoot } from "../tools/desktop-data-root.mjs";
import {
  buildInspection,
  parseArgs,
  verifyNativeProjectLink,
} from "../tools/capcut-draft-inspection-cli.mjs";

function fixture() {
  return {
    canvas_config: { width: 1080, height: 1920 },
    materials: { videos: [
      { id: "reused-material", material_name: "réutilisé.mp4", path: "C:\\media\\reused.mp4", width: 1080, height: 1920, duration: 5000000 },
      { id: "original-material", material_name: "original.mp4", path: "C:\\media\\original.mp4", width: 1080, height: 1920, duration: 5000000 },
    ] },
    tracks: [{ type: "video", id: "track-1", segments: [
      { id: "reused-segment", material_id: "reused-material", target_timerange: { start: 0, duration: 2000000 }, clip: { flip: { horizontal: false } } },
      { id: "original-segment", material_id: "original-material", target_timerange: { start: 2000000, duration: 2000000 }, clip: { flip: { horizontal: false } } },
    ] }],
  };
}

test("the draft inspector groups visible video media and returns stable ids", () => {
  const report = inspectDraftMedia(fixture());
  assert.equal(report.length, 2);
  assert.equal(report[0].occurrences.length, 1);
  assert.match(report[0].mediaId, /^visual-media-/);
  assert.deepEqual(
    new Set(report.map((media) => media.name)),
    new Set(["réutilisé.mp4", "original.mp4"]),
  );
});

test("the CapCut catalog includes photos and audio while the draft report stays video-only", () => {
  const data = fixture();
  data.materials.photos = [{ id: "photo-1", material_name: "photo.png", path: "C:\\media\\photo.png" }];
  data.materials.audios = [{ id: "audio-1", material_name: "voice.wav", path: "C:\\media\\voice.wav" }];
  const catalog = inspectCapcutMediaCatalog(data);
  assert.deepEqual(new Set(catalog.map((media) => media.kind)), new Set(["video", "image", "audio"]));
  assert.equal(catalog.filter((media) => media.kind === "video").length, 2);
  assert.equal(inspectDraftMedia(data).length, 2);
});

test("content origins outside the documented set fall back to original", () => {
  assert.equal(normalizeContentOrigin("reused"), "reused");
  assert.equal(normalizeContentOrigin("mixed"), "mixed");
  assert.equal(normalizeContentOrigin("hybrid"), "hybrid");
  assert.equal(normalizeContentOrigin("invented"), "original");
  assert.equal(normalizeContentOrigin(undefined), "original");
});

test("timeline discovery and fingerprinting cover the draft mirrors", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-draft-inspection-timelines-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const nested = path.join(root, "Timelines", "timeline-a");
  await mkdir(nested, { recursive: true });
  await writeFile(path.join(root, "draft_content.json"), "{\"a\":1}");
  await writeFile(path.join(root, "draft_info.json"), "{\"a\":1}");
  await writeFile(path.join(nested, "template-2.tmp"), "{\"a\":2}");
  const files = await timelineFiles(root);
  assert.deepEqual(files.map((file) => path.basename(file)).sort(), ["draft_content.json", "draft_info.json", "template-2.tmp"]);
  const first = await fingerprintTimelineFiles(files);
  assert.match(first, /^[0-9a-f]{64}$/);
  await writeFile(path.join(root, "draft_content.json"), "{\"a\":2}");
  assert.notEqual(await fingerprintTimelineFiles(files), first, "une écriture dans le brouillon change l’empreinte");
});

async function draftFixture(t, { title = "Projet synthétique", draftId = "draft-synthetic" } = {}) {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-draft-inspection-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const local = path.join(root, "AppData", "Local");
  const dataRoot = path.join(root, ".track-content", "TrackContent", "Desktop");
  const projectPath = path.join(local, "CapCut", "User Data", "Projects", "com.lveditor.draft", draftId);
  const mediaPath = path.join(root, "reuse.mp4");
  await mkdir(projectPath, { recursive: true });
  await mkdir(dataRoot, { recursive: true });
  await writeFile(mediaPath, "synthetic video placeholder");
  const timeline = {
    id: draftId, name: title, duration: 4_000_000, fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    materials: {
      videos: [{ id: "source-material", material_name: "reuse.mp4", path: mediaPath, duration: 4_000_000, width: 1080, height: 1920 }],
      photos: [{ id: "photo-material", material_name: "habillage.png", path: path.join(root, "habillage.png") }],
    },
    tracks: [{ id: "track-source", type: "video", name: "Piste originale", render_index: 0, segments: [
      { id: "segment-source", material_id: "source-material", source_timerange: { start: 0, duration: 2_000_000 }, target_timerange: { start: 1_000_000, duration: 2_000_000 }, visible: true, clip: { flip: { horizontal: false } } },
    ] }],
  };
  const text = `${JSON.stringify(timeline, null, 2)}\n`;
  await Promise.all([
    writeFile(path.join(projectPath, "draft_content.json"), text),
    writeFile(path.join(projectPath, "template-2.tmp"), text),
    writeFile(path.join(projectPath, "draft_meta_info.json"), `${JSON.stringify({ draft_id: draftId, draft_name: title, tm_duration: 4_000_000 }, null, 2)}\n`),
  ]);
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    database.exec(`
      CREATE TABLE projects(project_id TEXT PRIMARY KEY, title TEXT NOT NULL, archived_at_ms INTEGER);
      CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
      INSERT INTO projects(project_id,title,archived_at_ms) VALUES('project-a','${title}',NULL);
      INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title) VALUES('project-a','${draftId}','${title}','${title}');
    `);
  } finally { database.close(); }
  const previousEnv = Object.fromEntries(["LOCALAPPDATA", "APPDATA", "USERPROFILE", "TRACK_CONTENT_DESKTOP_DATA_DIR"].map((key) => [key, process.env[key]]));
  process.env.LOCALAPPDATA = local;
  process.env.APPDATA = "";
  process.env.USERPROFILE = root;
  process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
  t.after(() => {
    for (const [key, value] of Object.entries(previousEnv)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  });
  return { root, dataRoot, projectPath, title, draftId };
}

test("inspection reads the linked draft without writing to it", async (t) => {
  const context = await draftFixture(t);
  const before = await Promise.all(await timelineFiles(context.projectPath));
  const fingerprintsBefore = await Promise.all(before.map(async (file) => await readFile(file)));
  const report = await inspectCapcutDraft(context.draftId);
  assert.equal(report.draftId, context.draftId);
  assert.equal(report.name, context.title);
  assert.equal(report.width, 1080);
  assert.equal(report.height, 1920);
  assert.match(report.sourceFingerprint, /^[0-9a-f]{64}$/);
  assert.equal(report.media.length, 1);
  assert.equal(report.media[0].fileName, "reuse.mp4");
  assert.equal(report.media[0].kind, "video");
  assert.equal(report.media[0].occurrences.length, 1);
  assert.deepEqual(report.catalog.map((media) => media.kind).sort(), ["image", "video"]);
  const after = await Promise.all(await timelineFiles(context.projectPath));
  const fingerprintsAfter = await Promise.all(after.map(async (file) => await readFile(file)));
  assert.deepEqual(fingerprintsAfter, fingerprintsBefore, "l’inspection ne modifie aucun fichier du brouillon");
});

test("an unknown draftId is refused instead of inspecting another project", async (t) => {
  await draftFixture(t);
  await assert.rejects(() => inspectCapcutDraft("draft-absent"), /introuvable/u);
});

test("the CLI accepts only the three hidden binding options", () => {
  const args = parseArgs(["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A"]);
  assert.deepEqual(args, { "project-id": "project-a", "draft-id": "draft-a", "project-title": "Projet A" });
  assert.throws(() => parseArgs(["--project-id", "p", "--draft-id", "d"]), /project-title est obligatoire/u);
  assert.throws(() => parseArgs(["--project-id", "p", "--draft-id", "d", "--project-title", "t", "--action", "mirror"]), /Options refusées/u);
  assert.throws(() => parseArgs(["--project-id", "p", "--project-id", "p2", "--draft-id", "d", "--project-title", "t"]), /Option répétée/u);
});

test("the CLI confines its durable data to the per-user Desktop folder", async (t) => {
  const context = await draftFixture(t);
  assert.equal(desktopDataRoot(process.env), context.dataRoot);
  // Régression : le pont natif fournit le profil partagé USERPROFILE, jamais
  // LOCALAPPDATA. Une racine calculée sur LOCALAPPDATA refusait chaque lancement GUI.
  assert.equal(
    desktopDataRoot({
      LOCALAPPDATA: path.join(context.root, "AppData", "Local"),
      TRACK_CONTENT_DESKTOP_DATA_DIR: context.dataRoot,
    }),
    context.dataRoot,
  );
  assert.equal(
    desktopDataRoot({ USERPROFILE: context.root }),
    path.join(context.root, ".track-content", "TrackContent", "Desktop"),
  );
  assert.throws(
    () => desktopDataRoot({ USERPROFILE: context.root, TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(context.root, "TrackContent", "Data") }),
    /TrackContent\/Desktop/u,
  );
  assert.throws(() => desktopDataRoot({ USERPROFILE: context.root, TRACK_CONTENT_DESKTOP_DATA_DIR: "TrackContent/Desktop" }), /absolu/u);
});

test("the binding check refuses a foreign owner, an unlinked draft and a changed title", async (t) => {
  const context = await draftFixture(t);
  assert.deepEqual(
    verifyNativeProjectLink({ dataRoot: context.dataRoot, projectId: "project-a", draftId: context.draftId, projectTitle: context.title }),
    { projectId: "project-a", draftId: context.draftId, title: context.title },
  );
  assert.throws(
    () => verifyNativeProjectLink({ dataRoot: context.dataRoot, projectId: "project-a", draftId: context.draftId, projectTitle: context.title, ownerProjectId: "project-b" }),
    /projectId reçu du registre/u,
  );
  assert.throws(
    () => verifyNativeProjectLink({ dataRoot: context.dataRoot, projectId: "project-a", draftId: "draft-other", projectTitle: context.title }),
    /liaison unique/u,
  );
  assert.throws(
    () => verifyNativeProjectLink({ dataRoot: context.dataRoot, projectId: "project-a", draftId: context.draftId, projectTitle: "Autre titre" }),
    /strictement identiques/u,
  );
});

test("the inspection receipt carries the public report and a verified Desktop artifact", async (t) => {
  const context = await draftFixture(t);
  const link = verifyNativeProjectLink({
    dataRoot: context.dataRoot, projectId: "project-a", draftId: context.draftId, projectTitle: context.title,
  });
  const result = await buildInspection({ dataRoot: context.dataRoot, context: link });
  assert.equal(result.format, "track-content-capcut-draft-inspection");
  assert.equal(result.schemaVersion, 1);
  assert.equal(result.toolId, "media");
  assert.equal(result.projectId, "project-a");
  assert.equal(result.report.draftId, context.draftId);
  assert.equal(result.report.name, context.title);
  assert.ok(Array.isArray(result.report.media) && result.report.media.length === 2);
  const media = result.report.media.find((item) => item.kind === "video");
  for (const field of ["mediaId", "path", "fileName", "name", "kind", "duration", "width", "height", "materialIds", "occurrences"]) {
    assert.ok(Object.hasOwn(media, field), `le média inspecté doit exposer « ${field} »`);
  }
  assert.deepEqual(media.materialIds, ["source-material"]);
  assert.equal(media.occurrences.length, 1);
  assert.ok(result.report.media.some((item) => item.kind === "image" && item.occurrences.length === 0));

  assert.equal(result.artifacts.length, 1);
  const artifact = result.artifacts[0];
  assert.equal(artifact.kind, "report");
  assert.equal(artifact.mimeType, "application/json");
  assert.ok(artifact.storageRef.startsWith(path.join(context.dataRoot, "artifacts", "media")));
  const bytes = await readFile(artifact.storageRef);
  assert.equal(bytes.length, artifact.sizeBytes);
  const stored = JSON.parse(bytes.toString("utf8"));
  assert.deepEqual(stored.report.media, result.report.media, "l’artefact conserve le rapport public exact");
  assert.equal(stored.report.draftId, context.draftId);
});

test("the CLI process answers the native bridge exactly as the Desktop validator expects", async (t) => {
  const context = await draftFixture(t);
  const cliPath = fileURLToPath(new URL("../tools/capcut-draft-inspection-cli.mjs", import.meta.url));
  const launch = (projectTitle) => spawnSync(
    process.execPath,
    ["--disable-warning=ExperimentalWarning", cliPath,
      "--project-id", "project-a", "--draft-id", context.draftId, "--project-title", projectTitle],
    { encoding: "utf8", env: process.env },
  );

  const refusal = launch("Titre qui n’est plus le titre lié");
  assert.notEqual(refusal.status, 0, "un titre qui ne correspond pas à la liaison doit échouer");
  assert.match(refusal.stderr, /titre Studio/u);

  const run = launch(context.title);
  assert.equal(run.status, 0, run.stderr);
  const receipt = JSON.parse(run.stdout.trim().split("\n").at(-1));
  assert.equal(receipt.format, "track-content-capcut-draft-inspection");
  assert.equal(receipt.schemaVersion, 1);
  assert.equal(receipt.projectId, "project-a");
  assert.equal(receipt.report.draftId, context.draftId);
  assert.equal(receipt.report.name, context.title);
  assert.equal(receipt.artifacts.length, 1);
  const [artifact] = receipt.artifacts;
  assert.equal(artifact.kind, "report");
  // Le pont natif ne garde que les fichiers sous les données Desktop partagées.
  assert.ok(path.normalize(artifact.storageRef).startsWith(path.normalize(context.dataRoot)));
  const bytes = await readFile(artifact.storageRef);
  assert.equal(bytes.length, artifact.sizeBytes);
  assert.equal(createHash("sha256").update(bytes).digest("hex"), artifact.sha256);
});
