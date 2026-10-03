import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import ffmpegStatic from "ffmpeg-static";
import {
  desktopDataRoot,
  advanceWatcherObservation,
  configureVisualVariationWatcherAt,
  ensureVisualVariationWatcherSchemaAt,
  parseArgs,
  parseMediaIds,
  probeFfmpeg,
  readVisualVariationWatcherAt,
  requestVisualVariationWatcherStopAt,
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
    CREATE TABLE projects(project_id TEXT PRIMARY KEY, title TEXT NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY, draft_id TEXT UNIQUE, studio_title TEXT, capcut_title TEXT);
    INSERT INTO projects(project_id, title) VALUES('project-a', 'Projet A');
    INSERT INTO capcut_links VALUES('project-a', 'draft-a', 'Projet A', 'Projet A');
  `);
  database.close();

  assert.deepEqual(verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A" }), {
    projectId: "project-a", draftId: "draft-a", title: "Projet A",
  });
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-other", projectTitle: "Projet A" }), /draftId refusé/u);
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet similaire" }), /titre Studio et le titre CapCut/u);
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", ownerProjectId: "project-b" }), /ne correspondent pas/u);
  const archive = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  archive.prepare("UPDATE projects SET archived_at_ms=? WHERE project_id=?").run(Date.now(), "project-a");
  archive.close();
  assert.throws(() => verifyNativeProjectLink({ dataRoot, projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A" }), /est archivé/u);
  const check = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  assert.equal(check.prepare("SELECT draft_id FROM capcut_links WHERE project_id='project-a'").get().draft_id, "draft-a");
  check.close();
});

test("visual variation watcher commands stay closed and require two equal observations", () => {
  const base = ["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A"];
  assert.equal(parseArgs(["--action", "watch-status", ...base]).action, "watch-status");
  assert.equal(parseArgs(["--action", "watch-start", ...base, "--media-ids", "[\"video-a\"]"]).action, "watch-start");
  assert.throws(() => parseArgs(["--action", "watch-stop", ...base, "--recipe-id", "warm"]), /n’accepte aucun paramètre/u);
  assert.throws(() => parseArgs(["--action", "watch-start", ...base, "--target-action", "mirror"]), /n’accepte que le projet lié/u);

  const first = advanceWatcherObservation({ pendingFingerprint: "", stableCount: 0 }, "fingerprint-a");
  assert.deepEqual(first, { pendingFingerprint: "fingerprint-a", stableCount: 1, ready: false });
  const second = advanceWatcherObservation(first, "fingerprint-a");
  assert.deepEqual(second, { pendingFingerprint: "fingerprint-a", stableCount: 2, ready: true });
  assert.deepEqual(advanceWatcherObservation(second, "fingerprint-b"), {
    pendingFingerprint: "fingerprint-b", stableCount: 1, ready: false,
  });
});

test("visual variation watcher configuration and pending stop persist in SQLite", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-visual-watcher-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const dataRoot = path.join(root, "Desktop");
  await mkdir(dataRoot, { recursive: true });
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  database.exec(`
    CREATE TABLE projects(project_id TEXT PRIMARY KEY, title TEXT NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY, draft_id TEXT UNIQUE, studio_title TEXT, capcut_title TEXT);
    INSERT INTO projects(project_id, title) VALUES('project-a', 'Projet A');
    INSERT INTO capcut_links VALUES('project-a', 'draft-a', 'Projet A', 'Projet A');
  `);
  database.close();
  ensureVisualVariationWatcherSchemaAt(dataRoot);

  const context = { projectId: "project-a", draftId: "draft-a", title: "Projet A" };
  const configured = configureVisualVariationWatcherAt(dataRoot, context, ["video-a"], {
    approvalId: "approval-a", approvedAtMs: 1_800_000_000_000,
  });
  assert.equal(configured.enabled, true);
  assert.deepEqual(configured.mediaIds, ["video-a"]);
  assert.equal(configured.approvalId, "approval-a");
  assert.equal(readVisualVariationWatcherAt(dataRoot, context.projectId).status, "watching");
  assert.throws(() => configureVisualVariationWatcherAt(dataRoot, context, ["video-b"], {
    approvalId: "approval-b", approvedAtMs: null,
  }), /Arrête la surveillance/u);

  const markInFlight = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  markInFlight.prepare("UPDATE visual_variation_watchers SET status='processing' WHERE project_id=?").run(context.projectId);
  markInFlight.close();
  const stopped = requestVisualVariationWatcherStopAt(dataRoot, context, true);
  assert.equal(stopped.enabled, false);
  assert.equal(stopped.status, "stopping");
  const persisted = readVisualVariationWatcherAt(dataRoot, context.projectId);
  assert.equal(persisted.enabled, false);
  assert.equal(persisted.status, "stopping");
  assert.equal(persisted.pendingFingerprint, "");
  assert.equal(persisted.stableCount, 0);
});
