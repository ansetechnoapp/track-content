import test from "node:test";
import assert from "node:assert/strict";
import os from "node:os";
import path from "node:path";
import { existsSync } from "node:fs";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { DatabaseSync } from "node:sqlite";
import { getAgentScript } from "../tools/agent-script-registry.mjs";
import { HYPERFRAMES_RENDER_RESOURCES, resolveHyperFramesRenderCpuThreads } from "../tools/hyperframes-render-resources.mjs";
import { buildHyperFramesRenderArgs, gpuH264ProbeArgs, parseArgs, preflightHyperFrames, resolveDesktopDataRoot, resolveRuntime } from "../tools/hyperframes-native-runner.mjs";

test("HyperFrames runner accepts only the versioned module's closed action options", () => {
  assert.deepEqual(parseArgs(["--action", "preflight", "--project-id", "00000001", "--quality", "preview"]), {
    action: "preflight", projectId: "00000001", quality: "preview",
  });
  assert.throws(() => parseArgs(["--action", "render", "--project-id", "p1", "--quality", "final", "--output", "C:\\unsafe.mp4"]), /Options refusées/u);
  assert.throws(() => parseArgs(["--action", "shell", "--project-id", "p1", "--quality", "final"]), /action doit/u);
  assert.throws(() => parseArgs(["--action", "render", "--project-id", "p1", "--quality", "draft"]), /quality doit/u);
});

test("HyperFrames uses direct GPU MP4 when a hardware H.264 encoder was validated", () => {
  assert.deepEqual(buildHyperFramesRenderArgs({ quality: "final", outputPath: "out.mp4", hardwareEncoder: "h264_qsv" }), [
    "render", "--gpu", "--quality", "standard", "--workers", "4", "--format", "mp4", "--output", "out.mp4",
  ]);
  assert.deepEqual(buildHyperFramesRenderArgs({ quality: "preview", outputPath: "intermediate.webm" }), [
    "render", "--quality", "draft", "--workers", "4", "--format", "webm", "--output", "intermediate.webm",
  ]);
});

test("HyperFrames hardware probe writes a full one-second MP4 sequence", () => {
  assert.deepEqual(gpuH264ProbeArgs("h264_qsv", "probe.mp4"), [
    "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i",
    "testsrc2=duration=1:size=640x360:rate=30", "-frames:v", "30", "-an", "-c:v", "h264_qsv",
    "-pix_fmt", "nv12", "-movflags", "+faststart", "probe.mp4",
  ]);
});

test("HyperFrames registry and runner share the same protected render budget", () => {
  assert.deepEqual(getAgentScript("hyperframes.render").resources, HYPERFRAMES_RENDER_RESOURCES);
  assert.deepEqual(HYPERFRAMES_RENDER_RESOURCES, {
    profile: "render",
    memoryMiB: 2304,
    cpuThreads: resolveHyperFramesRenderCpuThreads(),
    locks: ["heavy-render"],
  });
});

test("HyperFrames worker reservation adapts to the scheduler CPU limit", () => {
  assert.equal(resolveHyperFramesRenderCpuThreads({ logicalThreads: 8, configuredCpuThreads: "" }), 4);
  assert.equal(resolveHyperFramesRenderCpuThreads({ logicalThreads: 4, configuredCpuThreads: "" }), 2);
  assert.equal(resolveHyperFramesRenderCpuThreads({ logicalThreads: 2, configuredCpuThreads: "" }), 1);
  assert.equal(resolveHyperFramesRenderCpuThreads({ logicalThreads: 16, configuredCpuThreads: "3" }), 3);
});

test("HyperFrames data root is fixed to the per-user Track Content Desktop library", () => {
  const userProfile = "C:\\Users\\tester";
  const sharedRoot = path.join(userProfile, ".track-content", "TrackContent", "Desktop");
  assert.equal(resolveDesktopDataRoot({ USERPROFILE: userProfile, LOCALAPPDATA: "C:\\AppX\\virtualized", TRACK_CONTENT_DESKTOP_DATA_DIR: sharedRoot }).ready, true);
  const canonicalSharedRoot = path.toNamespacedPath(sharedRoot);
  const canonicalPrimary = resolveDesktopDataRoot({
    USERPROFILE: userProfile,
    TRACK_WORKTREE_IS_PRIMARY: "1",
    TRACK_CONTENT_DESKTOP_DATA_DIR: canonicalSharedRoot,
  });
  assert.equal(canonicalPrimary.ready, true, canonicalPrimary.reason);
  assert.equal(canonicalPrimary.path, sharedRoot);
  const denied = resolveDesktopDataRoot({ USERPROFILE: userProfile, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Temp\\elsewhere" });
  assert.equal(denied.ready, false);
  assert.match(denied.reason, /partagé/u);

  const worktreeId = "0123456789abcdef";
  const worktreeRoot = path.join(userProfile, ".track-content", "worktrees", worktreeId, "TrackContent", "Desktop");
  assert.equal(resolveDesktopDataRoot({
    USERPROFILE: userProfile,
    TRACK_WORKTREE_ID: worktreeId,
    TRACK_CONTENT_DESKTOP_DATA_DIR: worktreeRoot,
  }).ready, true);
  assert.equal(resolveDesktopDataRoot({
    USERPROFILE: userProfile,
    TRACK_WORKTREE_ID: worktreeId,
    TRACK_WORKTREE_IS_PRIMARY: "0",
    TRACK_CONTENT_DESKTOP_DATA_DIR: path.toNamespacedPath(worktreeRoot),
  }).ready, true);
  assert.equal(resolveDesktopDataRoot({
    USERPROFILE: userProfile,
    TRACK_WORKTREE_ID: "fedcba9876543210",
    TRACK_CONTENT_DESKTOP_DATA_DIR: worktreeRoot,
  }).ready, false);
  assert.equal(resolveDesktopDataRoot({
    USERPROFILE: userProfile,
    TRACK_WORKTREE_IS_PRIMARY: "0",
    TRACK_CONTENT_DESKTOP_DATA_DIR: sharedRoot,
  }).ready, false);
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

test("installed-mode preflight resolves the configured project root and blocks missing bundled engines without downloading", async () => {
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
    database.exec(`CREATE TABLE project_registry (
      folder_id TEXT PRIMARY KEY, project_id TEXT NOT NULL, title TEXT NOT NULL, draft_id TEXT,
      archived INTEGER NOT NULL, link_status TEXT NOT NULL, observed_capcut_title TEXT, link_issue TEXT
    )`);
    database.prepare(`INSERT INTO project_registry
      (folder_id, project_id, title, draft_id, archived, link_status, observed_capcut_title, link_issue)
      VALUES (?, ?, ?, ?, ?, ?, ?, ?)`)
      .run("00000008", "project-test", "Projet test", "draft-test", 0, "verified", "Projet test", "");
    database.close();

    const env = {
      ...process.env,
      USERPROFILE: userProfile,
      LOCALAPPDATA: path.join(temporaryRoot, "virtualized-local").replaceAll("/", "\\"),
      TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot,
      TRACK_CONTENT_PROJECT_ROOT: projectsRoot,
      TRACK_CONTENT_DESKTOP_RESOURCES_DIR: resources,
      TRACK_CONTENT_DESKTOP_RUNTIME_DIR: path.join(temporaryRoot, "missing-runtime"),
      TRACK_CONTENT_DESKTOP_FFMPEG_PATH: path.join(temporaryRoot, "missing-ffmpeg.exe"),
    };
    const report = await preflightHyperFrames({
      projectId: "project-test", quality: "preview", env,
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
    assert.equal(report.checks.find((check) => check.id === "gpu-encoder-probe").ready, false);
    assert.match(report.checks.find((check) => check.id === "hyperframes").detail, /aucun téléchargement/u);
    assert.match(report.blockers.join(" "), /Chromium headless local/u);
  } finally {
    const resolvedTemporaryRoot = path.resolve(temporaryRoot);
    assert.ok(resolvedTemporaryRoot.startsWith(path.resolve(os.tmpdir())), "cleanup target must stay under the OS temp directory");
    await rm(resolvedTemporaryRoot, { recursive: true, force: true });
  }
});
