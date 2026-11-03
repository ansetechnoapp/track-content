import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const PATCH = path.join(HERE, "patch-offline-fonts.mjs");
const AUTO_CHECK_START = 'if (!isHelp && !hasJsonFlag && command !== "upgrade" && command !== "events" && command !== "telemetry" && command !== "skills") {';
const AUTO_CHECKS = `${AUTO_CHECK_START}
  Promise.resolve().then(() => (init_autoUpdate(), autoUpdate_exports)).then((mod) => mod.reportCompletedUpdate()).catch(() => {
  });
  Promise.resolve().then(() => (init_updateCheck(), updateCheck_exports)).then(async (mod) => {
    const result = await mod.checkForUpdate().catch(() => null);
    if (result?.updateAvailable) {
      const auto = await Promise.resolve().then(() => (init_autoUpdate(), autoUpdate_exports)).catch(() => null);
      auto?.scheduleBackgroundInstall(result.latest, result.current);
    }
  });
  Promise.resolve().then(() => (init_skillsUpdateCheck(), skillsUpdateCheck_exports)).then(async (mod) => {
    await mod.checkSkillsForUpdate().catch(() => null);
  });
}
var commandStart = Date.now();`;

async function makePackage() {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-hyperframes-patch-test-"));
  const dist = path.join(root, "dist");
  await mkdir(dist, { recursive: true });
  await writeFile(path.join(root, "package.json"), JSON.stringify({ name: "hyperframes", version: "0.8.41" }));
  await writeFile(path.join(dist, "cli.js"), `GPU_PROBE_TIMEOUT_MS = 2e3;\nasync function fetchGoogleFont(familyName, options, fontText) {\n  const slug = fontSlug(familyName);\n}\nfunction spawnDetachedPreview(projectDir, stateHome, dependencies) {\n  const logFd = 1;\n  const spawn17 = dependencies.spawn ?? nodeSpawn;\n  const child = spawn17(dependencies.execPath ?? process.execPath, [], {\n        detached: true,\n        stdio: ["ignore", logFd, logFd],\n        env: process.env\n      });\n}\n${AUTO_CHECKS}\n`);
  return root;
}

test("patch disables packaged HyperFrames network checks and is idempotent", async () => {
  const root = await makePackage();
  try {
    const run = () => execFileSync(process.execPath, [PATCH, root], { encoding: "utf8" });
    assert.match(run(), /OFFLINE_FONTS_PATCH_V1/u);
    const patched = await readFile(path.join(root, "dist", "cli.js"), "utf8");
    assert.match(patched, /TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1/u);
    assert.match(patched, /TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1/u);
    assert.match(patched, /GPU_PROBE_TIMEOUT_MS = 15e3; \/\/ TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1/u);
    assert.match(patched, /windowsHide: true, \/\/ TRACK_CONTENT_DESKTOP_HIDDEN_PREVIEW_PATCH_V1/u);
    assert.match(patched, /return \[\];/u);
    assert.doesNotMatch(patched, /mod\.checkForUpdate\(\)\.catch\(\(\) => null\)/u);
    assert.doesNotMatch(patched, /mod\.checkSkillsForUpdate\(\)\.catch\(\(\) => null\)/u);
    const previous = patched;
    assert.match(run(), /HIDDEN_PREVIEW_PATCH_V1/u);
    assert.equal(await readFile(path.join(root, "dist", "cli.js"), "utf8"), previous);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("patch refuses an unexpected upstream CLI shape without changing it", async () => {
  const root = await makePackage();
  try {
    const cliPath = path.join(root, "dist", "cli.js");
    await writeFile(cliPath, "GPU_PROBE_TIMEOUT_MS = 3e3;\nasync function fetchGoogleFont(familyName, options, fontText) {\n  const slug = fontSlug(familyName);\n}\nsource changed\n");
    const original = await readFile(cliPath, "utf8");
    assert.throws(
      () => execFileSync(process.execPath, [PATCH, root], { encoding: "utf8", stdio: "pipe" }),
      /source HyperFrames a changé/u,
    );
    assert.equal(await readFile(cliPath, "utf8"), original);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
