import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import vm from 'node:vm';

test('composition preview, playback, pause and seek execute in the player page', async () => {
  const html = await readFile(new URL('../src/editing_studio/player.html', import.meta.url), 'utf8');
  const script = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)][0][1];
  const previews = [];
  const frames = [];
  const renderer = {
    setComposition() {},
    preview: (time, playing) => previews.push({ time, playing }),
  };
  const context = vm.createContext({
    document: { getElementById: () => ({}) },
    performance: { now: () => 0 },
    requestAnimationFrame: callback => frames.push(callback),
    window: {
      chrome: { webview: { postMessage() {} } },
      TCCompositionRenderer: {
        createCompositionRenderer: async () => renderer,
        normalizeComposition: source => source,
      },
    },
  });
  vm.runInContext(script, context);
  await new Promise(resolve => setImmediate(resolve));
  context.window.tcSetComposition({ durationUs: 2_000_000, videoClips: [], audioClips: [] }, 0.25, false, 1);
  assert.deepEqual(previews.at(-1), { time: 250_000, playing: false });
  context.window.tcCommand('play');
  assert.deepEqual(previews.at(-1), { time: 250_000, playing: true });
  frames.shift()(100);
  assert.deepEqual(previews.at(-1), { time: 350_000, playing: true });
  assert.equal(frames.length, 1, 'playback schedules the next frame');
  context.window.tcCommand('pause');
  frames.shift()(200);
  assert.deepEqual(previews.at(-1), { time: 350_000, playing: false });
  context.window.tcCommand('seek', 1);
  assert.deepEqual(previews.at(-1), { time: 1_000_000, playing: false });
});
