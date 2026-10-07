import test from "node:test";
import assert from "node:assert/strict";
import os from "node:os";
import path from "node:path";
import { existsSync } from "node:fs";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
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
  const userProfile = "C:\\Users\\tester";
  const sharedRoot = path.join(userProfile, ".track-content", "TrackContent", "Desktop");
  assert.equal(resolveDesktopDataRoot({ USERPROFILE: userProfile, LOCALAPPDATA: "C:\\AppX\\virtualized", TRACK_CONTENT_DESKTOP_DATA_DIR: sharedRoot }).ready, true);
  const denied = resolveDesktopDataRoot({ USERPROFILE: userProfile, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Temp\\elsewhere" });
  assert.equal(denied.ready, false);
  assert.match(denied.reason, /partagé/u);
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
    const defaultRuntime = resolveRuntime({ resourcesRoot, runtimeRoot: "", env: {}, platform: "win32" });
    const localRuntimeRoot = path.resolve("native/track-content-desktop/runtime");
    const localEnginePackage = path.join(localRuntimeRoot, "hyperframes", "node_modules", "hyperframes", "package.json");
    if (existsSync(localEnginePackage)) {
      assert.equal(defaultRuntime.engineRoot, path.join(localRuntimeRoot, "hyperframes", "node_modules", "hyperframes"));
      assert.equal(defaultRuntime.ffmpeg, path.join(localRuntimeRoot, "ffmpeg.exe"));
    } else {
      assert.equal(defaultRuntime.engineRoot, path.join(resourcesRoot, "hyperframes", "node_modules", "hyperframes"));
      assert.equal(defaultRuntime.ffmpeg, "ffmpeg.exe");
    }
  } finally {
    const resolvedTemporaryRoot = path.resolve(temporaryRoot);
    assert.ok(resolvedTemporaryRoot.startsWith(path.resolve(os.tmpdir())), "cleanup target must stay under the OS temp directory");
    await rm(resolvedTemporaryRoot, { recursive: true, force: true });
  }
});

test("HyperFrames ignores a stale runtime override when the packaged engine exists in the source runtime", async () => {
  const temporaryRoot = await mkdtemp(path.join(os.tmpdir(), "track-hyperframes-runtime-fallback-"));
  try {
    const resourcesRoot = path.join(temporaryRoot, "resources");
    const staleRuntimeRoot = path.join(temporaryRoot, "runtime");
    const packagedRuntimeRoot = path.join(temporaryRoot, "native", "track-content-desktop", "runtime");
    const engineRoot = path.join(packagedRuntimeRoot, "hyperframes", "node_modules", "hyperframes");
    await mkdir(path.join(engineRoot, "bin"), { recursive: true });
    await writeFile(path.join(engineRoot, "package.json"), JSON.stringify({ version: "0.8.41" }));
    await writeFile(path.join(packagedRuntimeRoot, "ffmpeg.exe"), "fixture");

    const paths = resolveRuntime({
      resourcesRoot,
      runtimeRoot: staleRuntimeRoot,
      packagedRuntimeRoot,
      env: {},
      platform: "win32",
    });

    assert.equal(paths.engineRoot, engineRoot);
    assert.equal(paths.engineEntry, path.join(engineRoot, "bin", "hyperframes.mjs"));
    assert.equal(paths.browser, path.join(packagedRuntimeRoot, "hyperframes", "chrome", "chrome-headless-shell.exe"));
    assert.equal(paths.ffmpeg, path.join(packagedRuntimeRoot, "ffmpeg.exe"));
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
    const userProfile = path.join(temporaryRoot, "profile");
    const dataRoot = path.join(userProfile, ".track-content", "TrackContent", "Desktop");
    const resources = path.join(temporaryRoot, "resources");
    const projectsRoot = path.join(temporaryRoot, "project");
    const projectDirectory = path.join(projectsRoot, "00000008");
    const compositionRoot = path.join(projectDirectory, "production", "hyperframes");
    await mkdir(dataRoot, { recursive: true });
    await mkdir(resources, { recursive: true });
    await mkdir(path.join(compositionRoot, "vendor"), { recursive: true });
    await writeFile(path.join(projectDirectory, "Info.md"), [
      "- Titre exact du projet : `Projet test`",
      "- Identifiant Studio (`projectId`) : `project-test`",
      "- Identifiant CapCut (`draftId`) : `draft-test`",
      "",
    ].join("\n"));
    await writeFile(path.join(compositionRoot, "index.html"), '<audio id="voice" src="assets/voice.mp3"></audio>');
    await writeFile(path.join(compositionRoot, "hyperframes.json"), JSON.stringify({ paths: { assets: "assets" } }));
    await writeFile(path.join(compositionRoot, "vendor", "gsap.min.js"), "/* local fixture */");
    const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
    database.exec("CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL)");
    database.prepare("INSERT INTO projects(project_id, title) VALUES (?, ?)").run("project-test", "Projet test");
    database.close();

    const env = {
      ...process.env,
      USERPROFILE: userProfile,
      LOCALAPPDATA: path.join(temporaryRoot, "virtualized-local").replaceAll("/", "\\"),
      TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot,
      TRACK_CONTENT_DESKTOP_RESOURCES_DIR: resources,
      TRACK_CONTENT_DESKTOP_RUNTIME_DIR: path.join(temporaryRoot, "missing-runtime"),
      TRACK_CONTENT_DESKTOP_FFMPEG_PATH: path.join(temporaryRoot, "missing-ffmpeg.exe"),
    };
    const report = await preflightHyperFrames({
      projectId: "project-test", quality: "preview", projectsRoot, env,
      packagedRuntimeRoot: path.join(temporaryRoot, "missing-packaged-runtime"),
    });
    assert.equal(report.schemaVersion, 1);
    assert.equal(report.project.projectId, "project-test");
    assert.equal(report.projectFolderId, "00000008");
    assert.equal(report.compositionRoot, compositionRoot);
    assert.equal(report.audioTrackPresent, true);
    assert.equal(report.checks.find((check) => check.id === "canonical-project").ready, true);
    assert.equal(report.checks.find((check) => check.id === "composition").ready, true);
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
