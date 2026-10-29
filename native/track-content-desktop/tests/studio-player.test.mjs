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

test('composition track mute silences and restores its audio clip in the player', async () => {
  const html = await readFile(new URL('../src/editing_studio/player.html', import.meta.url), 'utf8');
  const script = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)][0][1];
  const audioElements = [];
  const renderer = { setComposition() {}, preview() {} };
  const context = vm.createContext({
    document: {
      getElementById: () => ({}),
      createElement: tag => {
        assert.equal(tag, 'audio');
        const audio = {
          readyState: 0,
          currentTime: 0,
          paused: true,
          muted: false,
          volume: 1,
          addEventListener() {},
          pause() { this.paused = true; },
          play() { this.paused = false; return Promise.resolve(); },
          remove() {},
        };
        audioElements.push(audio);
        return audio;
      },
    },
    performance: { now: () => 0 },
    requestAnimationFrame() {},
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
  const makeComposition = muted => ({
    durationUs: 1_000_000,
    videoClips: [],
    audioClips: [{
      id: 'music', url: 'http://fixture/music.wav', startUs: 0, sourceInUs: 0,
      durationUs: 1_000_000, gain: 1, fadeInUs: 0, fadeOutUs: 0, muted,
    }],
    textAudio: { audio: [] },
  });

  context.window.tcSetComposition(makeComposition(true), 0, false, 1);
  assert.equal(audioElements.length, 1);
  assert.equal(audioElements[0].muted, true);
  assert.equal(audioElements[0].volume, 0);

  context.window.tcSetComposition(makeComposition(false), 0, false, 2);
  assert.equal(audioElements[0].muted, false);
  assert.equal(audioElements[0].volume, 1);
});
