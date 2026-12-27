import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import test from "node:test";
import { shouldCleanupHyperFramesRender } from "../tools/hyperframes-render-service.mjs";

test("Motion HyperFrames keeps the same 121 classic templates and 2 specialized recipes", async () => {
  const [shell, workspace] = await Promise.all([
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/motion-template-workspace.tsx", import.meta.url), "utf8"),
  ]);
  const { MOTION_TEMPLATE_CATALOG } = await import("../backend/domain/motion-template-catalog.ts");
  const specialized = new Set(["Chaîne multi-outils", "Audio & cartes animées"]);
  assert.match(shell, /"motion-hyperframes":\s*\{\s*label:\s*"Motion HyperFrames/);
  assert.match(workspace, /Templates Motion classiques/);
  assert.match(workspace, /effet HyperFrames/);
  assert.match(workspace, /useCreateHyperFramesMotionRenderMutation/);
  assert.doesNotMatch(workspace, /Remotion|motion-remotion-preview/);
  assert.equal(MOTION_TEMPLATE_CATALOG.filter((template) => !specialized.has(template.categoryName)).length, 121);
  assert.equal(MOTION_TEMPLATE_CATALOG.filter((template) => specialized.has(template.categoryName)).length, 2);
});

test("HyperFrames render failures retain diagnostics while cancellations and successes are cleaned", () => {
  assert.equal(shouldCleanupHyperFramesRender({ status: "completed", error: "" }), true);
  assert.equal(shouldCleanupHyperFramesRender({ status: "failed", error: "Le rendu WebM a été annulé; les fichiers partiels vont être nettoyés." }), true);
  assert.equal(shouldCleanupHyperFramesRender({ status: "failed", error: "pnpm a quitté avec le code 1 pendant l’encodage." }), false);
  assert.equal(shouldCleanupHyperFramesRender({ status: "running", error: "" }), false);
});

test("Desktop video renderers use HyperFrames and retain failed-job diagnostics", async () => {
  const runnerPaths = [
    "render-codex-training.mjs",
    "render-overlay-illustrations.mjs",
    "render-vectorization-test.mjs",
    "vectorize-render-job.mjs",
    "motion-sequence-desktop-runner.mjs",
  ];
  const runners = await Promise.all(runnerPaths.map((file) => readFile(new URL(`../tools/${file}`, import.meta.url), "utf8")));
  for (const runner of runners) {
    assert.match(runner, /HyperFrames|hyperframes-render-service/);
    assert.match(runner, /shouldCleanupHyperFramesRender/);
    assert.doesNotMatch(runner, /\bRemotion\b|from ["']remotion/u);
  }
  const { readdir } = await import("node:fs/promises");
  const registryDir = new URL("../tools/registry/", import.meta.url);
  const registryParts = [
    await readFile(new URL("../tools/agent-script-registry.mjs", import.meta.url), "utf8"),
    ...(await Promise.all((await readdir(registryDir)).filter((f) => f.endsWith(".mjs") || f.endsWith(".json")).map((f) => readFile(new URL(f, registryDir), "utf8")))),
  ];
  const registry = registryParts.join("\n");
  assert.match(registry, /"?id"?:\s*"video\.codex-training-render"[\s\S]*?"?entrypoint"?:\s*"tools\/render-codex-training\.mjs"/);
  assert.match(registry, /"?id"?:\s*"video\.overlay-render"[\s\S]*?"?entrypoint"?:\s*"tools\/render-overlay-illustrations\.mjs --project/);
});

test("the converted compositions no longer ship Remotion source or package dependencies", async () => {
  const manifest = JSON.parse(await readFile(new URL("../package.json", import.meta.url), "utf8"));
  const legacyDependencies = Object.keys({ ...manifest.dependencies, ...manifest.devDependencies }).filter((name) => name === "remotion" || name.startsWith("@remotion/"));
  assert.deepEqual(legacyDependencies, []);
  const lockfile = await readFile(new URL("../pnpm-lock.yaml", import.meta.url), "utf8");
  assert.doesNotMatch(lockfile, /@remotion\/|(?:^|\n)\s+remotion:/u);
  await assert.rejects(access(new URL("../remotion/", import.meta.url)), { code: "ENOENT" });
  await assert.rejects(access(new URL("../tools/remotion-runtime.mjs", import.meta.url)), { code: "ENOENT" });
});
