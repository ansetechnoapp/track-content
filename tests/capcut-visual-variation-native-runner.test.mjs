import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import ffmpegStatic from "ffmpeg-static";
import {
  desktopDataRoot,
  parseArgs,
  parseMediaIds,
  probeFfmpeg,
  verifyNativeProjectLink,
} from "../tools/capcut-visual-variation-native-runner.mjs";

test("visual variation exposes parsed FFmpeg filters as a JSON-safe list", () => {
  const result = probeFfmpeg(ffmpegStatic);
  assert.equal(result.ready, true, result.reason);
  assert.ok(Array.isArray(result.filters));
  assert.ok(result.filters.includes("scale"));
  assert.ok(result.filters.includes("fps"));
  assert.ok(Array.isArray(JSON.parse(JSON.stringify(result)).filters));
});

test("visual variation accepts only declared actions and option values", () => {
  const args = parseArgs([
    "--action", "preflight", "--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A",
    "--media-ids", "[\"media-a\"]", "--recipe-id", "warm", "--target-action", "render",
  ]);
  assert.equal(args.action, "preflight");
  assert.equal(args["recipe-id"], "warm");
  assert.throws(() => parseArgs(["--action", "shell", "--project-id", "p", "--draft-id", "d", "--project-title", "t"]), /action doit/u);
  assert.throws(() => parseArgs(["--action", "inspect", "--project-id", "p", "--draft-id", "d", "--project-title", "t", "--command", "cmd"]), /Options refusées/u);
  assert.throws(() => parseArgs(["--action", "inspect", "--project-id", "p", "--project-id", "p2", "--draft-id", "d", "--project-title", "t"]), /Option répétée/u);
});

test("visual variation media selection must be a bounded JSON string array", () => {
  assert.deepEqual(parseMediaIds("[\" a \",\"a\",\"b\"]"), ["a", "b"]);
  assert.throws(() => parseMediaIds("{\"id\":\"a\"}"), /identifiants texte valides/u);
  assert.throws(() => parseMediaIds("[1]"), /identifiants texte valides/u);
  assert.throws(() => parseMediaIds(JSON.stringify(Array.from({ length: 501 }, (_, index) => `id-${index}`))), /au plus 500/u);
});

test("native runner accepts only the configured per-user Desktop database", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-visual-root-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const localAppData = path.join(root, "AppData", "Local");
  const desktop = path.join(localAppData, "TrackContent", "Desktop");
  await mkdir(desktop, { recursive: true });
  assert.equal(desktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: desktop }), path.resolve(desktop));
  assert.throws(() => desktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(root, "outside") }), /doit correspondre/u);
  assert.throws(() => desktopDataRoot({ TRACK_CONTENT_DESKTOP_DATA_DIR: "relative" }), /doit désigner/u);
});

test("native runner verifies exact one-to-one project, title, and draft link read-only", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-visual-db-"));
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
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet similaire" }), /titre Studio et le titre CapCut/u);
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", ownerProjectId: "project-b" }), /ne correspondent pas/u);
  const check = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  assert.equal(check.prepare("SELECT draft_id FROM capcut_links WHERE project_id='project-a'").get().draft_id, "draft-a");
  check.close();
});
