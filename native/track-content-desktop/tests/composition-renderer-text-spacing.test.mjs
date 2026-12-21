import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';

const bridgeSource = await readFile(
  new URL('../resources/motion-runtimes/native-scene-bridge.js', import.meta.url),
  'utf8',
);

const compositorSource = await readFile(
  new URL('../resources/ui-v2/src/lib/studio/webgl2Compositor.ts', import.meta.url),
  'utf8',
);

test('native-scene-bridge exposes deterministic __tcSeek harness', () => {
  assert.match(bridgeSource, /window\.__tcSeek\s*=\s*seekTimelines/u);
  assert.match(bridgeSource, /\[data-start\]\[data-duration\]/u);
  assert.match(bridgeSource, /gsap\.globalTimeline\.pause/u);
});

test('webgl2Compositor provides single-pass WebGL 2 renderFrame', () => {
  assert.match(compositorSource, /export class WebGL2Compositor/u);
  assert.match(compositorSource, /renderFrame\(/u);
  assert.match(compositorSource, /webglcontextlost/u);
  assert.match(compositorSource, /webglcontextrestored/u);
});
