import test from "node:test";
import assert from "node:assert/strict";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { parseArgs, preflightHyperFrames, resolveDesktopDataRoot, resolveRuntime } from "../tools/hyperframes-native-runner.mjs";

test("HyperFrames runner accepts only the versioned module's closed action options", () => {
  assert.deepEqual(parseArgs(["--action", "preflight", "--project-id", "00000001", "--quality", "preview"]), {
    action: "preflight", projectId: "00000001", quality: "preview",
  });
  assert.throws(() => parseArgs(["--action", "render", "--project-id", "p1", "--quality", "final", "--output", "C:\\unsafe.mp4"]), /Options refusées/u);
  assert.throws(() => parseArgs(["--action", "shell", "--project-id", "p1", "--quality", "final"]), /action doit/u);
  assert.throws(() => parseArgs(["--action", "render", "--project-id", "p1", "--quality", "draft"]), /quality doit/u);
});

test("HyperFrames data root is fixed to the per-user Track Content Desktop library", () => {
  const localAppData = "C:\\Users\\tester\\AppData\\Local";
  assert.equal(resolveDesktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Users\\tester\\AppData\\Local\\TrackContent\\Desktop" }).ready, true);
  const denied = resolveDesktopDataRoot({ LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Temp\\elsewhere" });
  assert.equal(denied.ready, false);
  assert.match(denied.reason, /doit être/u);
});

test("packaged HyperFrames resolves its engine, browser and FFmpeg from the runtime tree assembled by the installer", async () => {
  const temporaryRoot = await mkdtemp(path.join(os.tmpdir(), "track-hyperframes-runtime-contract-"));
  try {
    const resourcesRoot = path.join(temporaryRoot, "resources");
    const runtimeRoot = path.join(temporaryRoot, "runtime");
    const engineRoot = path.join(runtimeRoot, "hyperframes", "node_modules", "hyperframes");
    await mkdir(path.join(engineRoot, "bin"), { recursive: true });
    await writeFile(path.join(engineRoot, "package.json"), JSON.stringify({ version: "0.8.41" }));
    await writeFile(path.join(runtimeRoot, "ffmpeg.exe"), "fixture");
    const paths = resolveRuntime({ resourcesRoot, runtimeRoot, env: {}, platform: "win32" });
    assert.equal(paths.engineRoot, engineRoot);
    assert.equal(paths.browser, path.join(runtimeRoot, "hyperframes", "chrome", "chrome-headless-shell.exe"));
    assert.equal(paths.ffmpeg, path.join(runtimeRoot, "ffmpeg.exe"));
    const resourcesFallback = resolveRuntime({ resourcesRoot, runtimeRoot: "", env: {}, platform: "win32" });
    assert.equal(resourcesFallback.engineRoot, path.join(resourcesRoot, "hyperframes", "node_modules", "hyperframes"));
    assert.equal(resourcesFallback.ffmpeg, "ffmpeg.exe");
  } finally {
    const resolvedTemporaryRoot = path.resolve(temporaryRoot);
    assert.ok(resolvedTemporaryRoot.startsWith(path.resolve(os.tmpdir())), "cleanup target must stay under the OS temp directory");
    await rm(resolvedTemporaryRoot, { recursive: true, force: true });
  }
});

test("HyperFrames preflight reports a missing Desktop library as a blocker before touching files", async () => {
  const original = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = "C:\\Temp\\unrelated";
  try {
    const result = await preflightHyperFrames({ projectId: "00000001", quality: "preview" });
    assert.equal(result.format, "track-content-hyperframes-preflight");
    assert.equal(result.schemaVersion, 1);
    assert.equal(result.ready, false);
    assert.equal(result.checks[0].id, "data-root");
    assert.match(result.blockers[0], /Bibliothèque Desktop/u);
  } finally {
    if (original === undefined) delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    else process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = original;
  }
});

test("installed-mode preflight accepts an existing Desktop project and blocks missing bundled engines without downloading", async () => {
  const temporaryRoot = await mkdtemp(path.join(os.tmpdir(), "track-hyperframes-preflight-"));
  try {
    const localAppData = path.join(temporaryRoot, "local");
    const dataRoot = path.join(localAppData, "TrackContent", "Desktop");
    const resources = path.join(temporaryRoot, "resources");
    await mkdir(dataRoot, { recursive: true });
    await mkdir(resources, { recursive: true });
    const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
    database.exec("CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL)");
    database.prepare("INSERT INTO projects(project_id, title) VALUES (?, ?)").run("project-test", "Projet test");
    database.close();

    const runner = fileURLToPath(new URL("../tools/hyperframes-native-runner.mjs", import.meta.url));
    const result = spawnSync(process.execPath, [runner, "--action", "preflight", "--project-id", "project-test", "--quality", "preview"], {
      encoding: "utf8",
      windowsHide: true,
      env: { ...process.env, LOCALAPPDATA: localAppData, TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot, TRACK_CONTENT_DESKTOP_RESOURCES_DIR: resources },
      timeout: 20_000,
    });
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(result.stdout.trim());
    assert.equal(report.schemaVersion, 1);
    assert.equal(report.project.projectId, "project-test");
    assert.equal(report.ready, false);
    assert.equal(report.checks.find((check) => check.id === "hyperframes").ready, false);
    assert.equal(report.checks.find((check) => check.id === "offline-fonts").ready, false);
    assert.match(report.checks.find((check) => check.id === "hyperframes").detail, /aucun téléchargement/u);
    assert.match(report.blockers.join(" "), /Chromium headless local/u);
  } finally {
    const resolvedTemporaryRoot = path.resolve(temporaryRoot);
    assert.ok(resolvedTemporaryRoot.startsWith(path.resolve(os.tmpdir())), "cleanup target must stay under the OS temp directory");
    await rm(resolvedTemporaryRoot, { recursive: true, force: true });
  }
});
