import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import {
  desktopDataRoot,
  estimateCapcutProjectBytes,
  parseArgs,
  parseMediaIds,
  verifyNativeProjectLink,
} from "../tools/capcut-frame-animation-native-runner.mjs";

test("frame animation accepts only declared actions and bounded settings", () => {
  const args = parseArgs([
    "--action", "capture", "--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A",
    "--media-ids", "[\"media-a\"]", "--mode", "batch", "--capture-density", "manual", "--capture-count", "90",
    "--duration", "4", "--audio", "true", "--template-json", "{\"layout\":\"grid\"}",
  ]);
  assert.equal(args.action, "capture");
  assert.equal(args.mode, "batch");
  assert.equal(args["capture-count"], "90");
  assert.equal(args.audio, "true");
  assert.equal(args.template.layout, "grid");
  assert.throws(() => parseArgs(["--action", "shell", "--project-id", "p", "--draft-id", "d", "--project-title", "t"]), /action doit/u);
  assert.throws(() => parseArgs(["--action", "inspect", "--project-id", "p", "--draft-id", "d", "--project-title", "t", "--command", "cmd"]), /Options refusées/u);
  assert.throws(() => parseArgs(["--action", "inspect", "--project-id", "p", "--project-id", "p2", "--draft-id", "d", "--project-title", "t"]), /Option répétée/u);
  assert.throws(() => parseArgs(["--action", "capture", "--project-id", "p", "--draft-id", "d", "--project-title", "t", "--capture-count", "151"]), /30 à 150/u);
  assert.throws(() => parseArgs(["--action", "preflight", "--project-id", "p", "--draft-id", "d", "--project-title", "t", "--target-action", "exec"]), /target-action doit/u);
});

test("CapCut insertion preflight estimates the project copy and skips lock markers", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-frame-animation-size-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const nested = path.join(root, "Timelines", "timeline-a");
  await mkdir(nested, { recursive: true });
  await mkdir(path.join(root, ".locked"), { recursive: true });
  await writeFile(path.join(root, "draft_content.json"), "timeline");
  await writeFile(path.join(nested, "template-2.tmp"), "mirror");
  await writeFile(path.join(root, ".locked", "lock"), "ignore");
  assert.equal(await estimateCapcutProjectBytes(root), Buffer.byteLength("timeline") + Buffer.byteLength("mirror"));
});

test("frame animation requires a unique bounded media ID array", () => {
  assert.deepEqual(parseMediaIds("[\"media-a\",\"media-b\"]"), ["media-a", "media-b"]);
  assert.throws(() => parseMediaIds("{\"id\":\"media-a\"}"), /identifiants texte valides/u);
  assert.throws(() => parseMediaIds("[1]"), /identifiants texte valides/u);
  assert.throws(() => parseMediaIds("[\"media-a\",\"media-a\"]"), /en double/u);
  assert.throws(() => parseMediaIds(JSON.stringify(Array.from({ length: 501 }, (_, index) => `media-${index}`))), /au plus 500/u);
});

test("frame animation confines durable data to the per-user Desktop folder", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-frame-animation-root-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const localAppData = path.join(root, "AppData", "Local");
  const desktop = path.join(localAppData, "TrackContent", "Desktop");
  await mkdir(desktop, { recursive: true });
  assert.equal(desktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: desktop }), path.resolve(desktop));
  assert.throws(() => desktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(root, "outside") }), /doit correspondre/u);
  assert.throws(() => desktopDataRoot({ TRACK_CONTENT_DESKTOP_DATA_DIR: "relative" }), /doit désigner/u);
});

test("frame animation checks the exact project, CapCut draft and title link read-only", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-frame-animation-db-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const dataRoot = path.join(root, "Desktop");
  await mkdir(dataRoot, { recursive: true });
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  database.exec(`
    CREATE TABLE projects(project_id TEXT PRIMARY KEY, title TEXT NOT NULL);
    CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY, draft_id TEXT UNIQUE, studio_title TEXT, capcut_title TEXT);
    INSERT INTO projects VALUES('project-a', 'Projet A');
    INSERT INTO capcut_links VALUES('project-a', 'draft-a', 'Projet A', 'Projet A');
  `);
  database.close();

  assert.deepEqual(verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A" }), {
    projectId: "project-a", draftId: "draft-a", title: "Projet A",
  });
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-other", projectTitle: "Projet A" }), /draftId refusé/u);
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet proche" }), /titre Studio et le titre CapCut/u);
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", ownerProjectId: "project-b" }), /ne correspondent pas/u);
  const check = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  assert.equal(check.prepare("SELECT draft_id FROM capcut_links WHERE project_id='project-a'").get().draft_id, "draft-a");
  check.close();
});
