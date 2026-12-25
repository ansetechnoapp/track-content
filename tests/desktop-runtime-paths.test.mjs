import test from "node:test";
import assert from "node:assert/strict";
import os from "node:os";
import path from "node:path";
import { existsSync } from "node:fs";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { resolveDesktopDataRoot, resolveRuntime } from "../tools/desktop-runtime-paths.mjs";

test("the Desktop data root is fixed to the per-user Track Content Desktop library", () => {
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

test("the packaged runtime resolves its engine, browser and FFmpeg from the runtime tree assembled by the installer", async () => {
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

test("the runtime lookup ignores a stale override when the packaged engine exists in the source runtime", async () => {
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
