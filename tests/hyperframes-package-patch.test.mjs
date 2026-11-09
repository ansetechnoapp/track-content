import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const patcher = fileURLToPath(new URL("../native/track-content-desktop/packaging/hyperframes-runtime/patch-offline-fonts.mjs", import.meta.url));
const AUTO_CHECK_START = 'if (!isHelp && !hasJsonFlag && command !== "upgrade" && command !== "events" && command !== "telemetry" && command !== "skills") {';
const AUTO_CHECKS = `${AUTO_CHECK_START}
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

const PREVIEW_SPAWN = `{
        detached: true,
        stdio: ["ignore", logFd, logFd],
        env: process.env
      }`;

async function fixture(t, version = "0.8.41") {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-hyperframes-offline-patch-"));
  t.after(async () => {
    const resolved = path.resolve(root);
    assert.ok(resolved.startsWith(path.resolve(os.tmpdir())), "cleanup target must stay under the OS temp directory");
    await rm(resolved, { recursive: true, force: true });
  });
  const packageRoot = path.join(root, "node_modules", "hyperframes");
  await mkdir(path.join(packageRoot, "dist"), { recursive: true });
  await writeFile(path.join(packageRoot, "package.json"), JSON.stringify({ name: "hyperframes", version }));
  await writeFile(path.join(packageRoot, "dist", "cli.js"), `const GPU_PROBE_TIMEOUT_MS = 2e3;\nasync function fetchGoogleFont(familyName, options, fontText) {\n  const slug = fontSlug(familyName);\n  return [];\n}\n${AUTO_CHECKS}\n${PREVIEW_SPAWN}\n`);
  return packageRoot;
}

test("le correctif des polices HyperFrames cible la version empaquetée et reste idempotent", async (t) => {
  const packageRoot = await fixture(t);
  const run = () => spawnSync(process.execPath, [patcher, packageRoot], { encoding: "utf8", windowsHide: true });

  const first = run();
  assert.equal(first.status, 0, first.stderr);
  const cliPath = path.join(packageRoot, "dist", "cli.js");
  const patched = await readFile(cliPath, "utf8");
  assert.match(patched, /TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1\n {2}return \[\];\n {2}const slug/u);
  assert.match(patched, /TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1/u);
  assert.match(patched, /GPU_PROBE_TIMEOUT_MS = 15e3; \/\/ TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1/u);
  assert.doesNotMatch(patched, /mod\.checkForUpdate\(\)\.catch\(\(\) => null\)/u);
  assert.doesNotMatch(patched, /mod\.checkSkillsForUpdate\(\)\.catch\(\(\) => null\)/u);

  const second = run();
  assert.equal(second.status, 0, second.stderr);
  assert.match(second.stdout, /TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1/u);
  assert.equal(await readFile(cliPath, "utf8"), patched);
});

test("le correctif HyperFrames refuse une version inattendue sans toucher au bundle", async (t) => {
  const packageRoot = await fixture(t, "0.8.42");
  const cliPath = path.join(packageRoot, "dist", "cli.js");
  const before = await readFile(cliPath, "utf8");
  const result = spawnSync(process.execPath, [patcher, packageRoot], { encoding: "utf8", windowsHide: true });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /attend HyperFrames 0\.8\.41/u);
  assert.equal(await readFile(cliPath, "utf8"), before);
});

test("le correctif HyperFrames échoue fermé si son point d’insertion a changé", async (t) => {
  const packageRoot = await fixture(t);
  const cliPath = path.join(packageRoot, "dist", "cli.js");
  const before = "async function fetchGoogleFont(familyName, options, fontText) {\n  const changed = true;\n}\n";
  await writeFile(cliPath, before);
  const result = spawnSync(process.execPath, [patcher, packageRoot], { encoding: "utf8", windowsHide: true });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /source HyperFrames a changé/u);
  assert.equal(await readFile(cliPath, "utf8"), before);
});
