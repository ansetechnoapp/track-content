import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import test from "node:test";
import { buildStickmanDemoAnimation } from "../app/domain/stickman-demo-hyperframes/animation.ts";
import { STICKMAN_DEMO_SCENES } from "../app/domain/stickman-demo-hyperframes/data.ts";
import { buildStickmanDemoHyperFramesComponent } from "../app/domain/stickman-demo-hyperframes/component.ts";
import { buildStickmanDemoMarkup } from "../app/domain/stickman-demo-hyperframes/markup.ts";
import { stickmanDemoDurationSeconds, stickmanFrameAtSeconds, stickmanFrameState } from "../app/domain/stickman-demo-hyperframes/timing.ts";
import { STICKMAN_DEMO_HYPERFRAMES } from "../app/domain/stickman-demo-hyperframes/types.ts";

test("Stickman Demo keeps its scene data and frame timing deterministic", () => {
  assert.equal(STICKMAN_DEMO_HYPERFRAMES.frameCount, 1800);
  assert.equal(STICKMAN_DEMO_SCENES.length, 8);
  assert.equal(stickmanDemoDurationSeconds(), 60);
  assert.equal(stickmanFrameAtSeconds(0), 0);
  assert.equal(stickmanFrameAtSeconds(1), 30);
  assert.equal(stickmanFrameAtSeconds(60), 1799);
  assert.equal(stickmanFrameAtSeconds(Number.NaN), 0);
  assert.deepEqual(stickmanFrameState(0), stickmanFrameState(0));
  assert.equal(stickmanFrameState(0).sceneIndex, 0);
  assert.equal(stickmanFrameState(1800).sceneIndex, 7);
  assert.equal(stickmanFrameState(690).sceneIndex, 3);
  assert.ok(STICKMAN_DEMO_SCENES.every((scene) => scene.end > scene.start));
});

test("Stickman markup, styles and GSAP timeline satisfy the HyperFrames contract", () => {
  const markup = buildStickmanDemoMarkup();
  const animation = buildStickmanDemoAnimation();
  const html = buildStickmanDemoHyperFramesComponent({ stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js" });
  assert.match(markup, /class="clip stickman-stage relative h-full w-full overflow-hidden"/);
  assert.match(markup, /data-composition-id="stickman-demo"/);
  assert.equal([...markup.matchAll(/data-scene="\d"/gu)].length, 8);
  assert.match(markup, /class="clock-shell"/);
  assert.match(markup, /data-layout-allow-occlusion="true"/);
  assert.match(markup, /data-layout-allow-overlap="true"/);
  assert.match(markup, /data-layout-allow-overflow="true"/);
  assert.match(animation, /window\.__timelines=window\.__timelines\|\|\{\}/);
  assert.match(animation, /gsap\.timeline\(\{paused:true\}\)/);
  assert.match(animation, /function stickmanFrameState/);
  assert.ok(animation.length < 20_000);
  assert.ok(html.length < 120_000);
  assert.match(html, /<style>[\s\S]*\.clock-shell/);
  assert.match(html, /\.stickman-label\{[^}]*font-size:16px[^}]*letter-spacing:2px/);
  assert.match(html, /\.clock-caption\{[^}]*top:208px;bottom:auto/);
  assert.match(html, /\.reality-card\{[^}]*height:340px/);
  assert.doesNotMatch(html, /bottom:-58px|height:300px/);
  assert.match(html, /vendor\/gsap\.min\.js/);
});

test("Motion HyperFrames keeps the same 121 classic templates and 2 specialized recipes", async () => {
  const [shell, workspace] = await Promise.all([
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/motion-template-workspace.tsx", import.meta.url), "utf8"),
  ]);
  const { MOTION_TEMPLATE_CATALOG } = await import("../app/domain/motion-template-catalog.ts");
  const specialized = new Set(["Chaîne multi-outils", "Audio & cartes animées"]);
  assert.match(shell, /"motion-hyperframes":\s*\{\s*label:\s*"Motion HyperFrames"/);
  assert.match(workspace, /Templates Motion classiques/);
  assert.match(workspace, /effet HyperFrames/);
  assert.match(workspace, /useCreateHyperFramesMotionRenderMutation/);
  assert.doesNotMatch(workspace, /Remotion|motion-remotion-preview/);
  assert.equal(MOTION_TEMPLATE_CATALOG.filter((template) => !specialized.has(template.categoryName)).length, 121);
  assert.equal(MOTION_TEMPLATE_CATALOG.filter((template) => specialized.has(template.categoryName)).length, 2);
});

test("Stickman render timeout starts after the shared rendering lease is acquired", async () => {
  const runner = await readFile(new URL("../tools/render-stickman-demo.mjs", import.meta.url), "utf8");
  assert.match(runner, /queueDeadline = Date\.now\(\) \+ 35 \* 60 \* 1000/);
  assert.match(runner, /job\.status === "running" && renderStarted === null/);
  assert.match(runner, /renderDeadline = now \+ 45 \* 60 \* 1000/);
  assert.match(runner, /FFMPEG_TIMEOUT_MS = 30 \* 60 \* 1000/);
  assert.match(runner, /job\.status === "queued" && now >= queueDeadline/);
  assert.match(runner, /job\.status === "running" && renderDeadline && now >= renderDeadline/);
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
