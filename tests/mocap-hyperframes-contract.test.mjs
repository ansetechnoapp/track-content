import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { buildMocapHyperFramesComponent } from "../app/domain/mocap-stickman-hyperframes/component.ts";
import { getMocapFrameState } from "../app/domain/mocap-stickman-hyperframes/timing.ts";
import { DEFAULT_STICKMAN_PRESET, STICKMAN_PRESETS } from "../app/domain/mocap-stickman-hyperframes/types.ts";

const dataPath = new URL("../app/domain/mocap-stickman-hyperframes/data/stickman-mocap-5s.json", import.meta.url);

test("Mocap HyperFrames conserve 150 images et calcule des poses déterministes", async () => {
  const data = JSON.parse(await readFile(dataPath, "utf8"));
  assert.equal(data.frames.length, 150);
  assert.equal(data.metadata.outputFrames, 150);
  assert.equal(data.metadata.durationSeconds, 5);
  for (const frame of [0, 34, 58, 92, 108, 149]) {
    const first = getMocapFrameState(data, frame, STICKMAN_PRESETS[DEFAULT_STICKMAN_PRESET]);
    const second = getMocapFrameState(data, frame, STICKMAN_PRESETS[DEFAULT_STICKMAN_PRESET]);
    assert.deepEqual(first, second, `frame ${frame}`);
  }
  assert.equal(data.metadata.checkpoints.length, 9);
});

test("le composant HyperFrames publie le contrat seekable et garde ses modules séparés", async () => {
  const data = JSON.parse(await readFile(dataPath, "utf8"));
  const html = buildMocapHyperFramesComponent(data, {
    compositionId: "mocap-stickman",
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
  });
  assert.match(html, /data-composition-id="mocap-stickman"/u);
  assert.match(html, /data-width="1080"/u);
  assert.match(html, /data-height="1920"/u);
  assert.match(html, /data-duration="5"/u);
  assert.match(html, /data-fps="30"/u);
  assert.match(html, /window\.__timelines\[config\.compositionId\]/u);
  assert.match(html, /@font-face\{font-family:"SFMono-Regular"/u);
  assert.doesNotMatch(html, /@remotion|Remotion/u);
});

test("le runner Mocap ne charge plus les paquets Remotion", async () => {
  const runner = await readFile(new URL("../tools/render-mocap-stickman.mjs", import.meta.url), "utf8");
  assert.doesNotMatch(runner, /@remotion|Remotion/u);
  assert.match(runner, /createHyperFramesCompositionRender/u);
  assert.match(runner, /withResourceLease/u);
});
