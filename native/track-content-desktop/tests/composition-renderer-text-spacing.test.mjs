import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import vm from 'node:vm';

const rendererSource = await readFile(
  new URL('../src/editing_studio/composition-renderer.js', import.meta.url),
  'utf8',
);
const window = {};
vm.runInNewContext(rendererSource, { window });

test('Pixi text spacing is measured with the following word', () => {
  const measurements = [];
  class FakeText {
    constructor({ text }) {
      this.text = text;
      const characters = [...text];
      this.width = characters.reduce((width, character, index) => {
        if (!/\s/u.test(character)) return width + 20;
        const hasTextAfter = characters.slice(index + 1).some((next) => !/\s/u.test(next));
        return width + (hasTextAfter ? 10 : 0);
      }, 0);
      measurements.push(this);
    }

    destroy() {
      this.destroyed = true;
    }
  }

  const measure = window.TCCompositionRenderer.measureTokenPrefixWidth;
  assert.equal(measure({ Text: FakeText }, ' ', 'mot.', {}, 80), 10);
  assert.equal(measure({ Text: FakeText }, '   ', 'mot.', {}, 80), 30);
  assert.equal(measure({ Text: FakeText }, '', 'mot.', {}, 80), 0);
  assert.equal(measurements.length, 2);
  assert.ok(measurements.every((measurement) => measurement.destroyed));
  assert.match(
    rendererSource,
    /measureTokenPrefixWidth\(PIXI, prefixText, segment\.text, prefixStyle, node\.width\)/u,
    'buildTextRuntime must use the measured separator width for token placement',
  );
});

test('Fixed-width text boxes keep left and right aligned content inside the centered box', () => {
  const offset = window.TCCompositionRenderer.resolveTextBoxContentOffsetX;
  assert.equal(offset(44, 'left', 1920), -422.4);
  assert.equal(offset(44, 'center', 1920), 0);
  assert.equal(offset(44, 'right', 1920), 422.4);
  assert.equal(offset(undefined, 'left', 1920), 0);
  assert.match(
    rendererSource,
    /textContent\.position\.x = resolveTextBoxContentOffsetX\(/u,
    'buildTextRuntime must align text content to the fixed-width box edge',
  );
});

test('Overlapping text clips on the same track only display the latest started clip to avoid collisions', () => {
  const resolve = window.TCCompositionRenderer.resolveVisibleTextClips;
  const clipA = { id: 'a', trackIndex: 0, startUs: 1000000, durationUs: 5000000, text: 'Premier texte' };
  const clipB = { id: 'b', trackIndex: 0, startUs: 2000000, durationUs: 3000000, text: 'Deuxieme texte superpose' };
  const clipC = { id: 'c', trackIndex: 1, startUs: 1500000, durationUs: 2000000, text: 'Piste distincte' };

  const visible = resolve([clipA, clipB, clipC]);
  assert.equal(visible.size, 2);
  assert.ok(!visible.has(clipA), 'Clip A on track 0 should be masked by later clip B');
  assert.ok(visible.has(clipB), 'Clip B on track 0 should be visible as the latest started');
  assert.ok(visible.has(clipC), 'Clip C on track 1 should be visible independently');
});

test('Quiz answer glow uses layout geometry retained by the runtime update', () => {
  const layout = window.TCCompositionRenderer.resolveQuizLayout;
  const glowBounds = window.TCCompositionRenderer.resolveQuizAnswerGlowBounds;
  const portrait = glowBounds(layout(1080, 1920));
  assert.deepEqual([portrait.x, portrait.y, portrait.width, portrait.height], [68, 1532, 944, 180]);

  const landscape = glowBounds(layout(1920, 1080));
  assert.ok(Math.abs(landscape.x - 991.2827586) < 0.001);
  assert.ok(Math.abs(landscape.y - 748.8827586) < 0.001);
  assert.ok(Math.abs(landscape.width - 839.8344828) < 0.001);
  assert.ok(Math.abs(landscape.height - 165.4344828) < 0.001);
  const calls = [];
  const answerGlow = {
    clear() { calls.push(['clear']); return this; },
    roundRect(...args) { calls.push(['roundRect', ...args]); return this; },
    stroke(style) { calls.push(['stroke', style]); return this; },
  };
  window.TCCompositionRenderer.drawQuizAnswerGlow({ answerGlow, answerGlowBounds: portrait, scale: 1 });
  assert.deepEqual(calls[0], ['clear']);
  assert.deepEqual(calls[1], ['roundRect', 68, 1532, 944, 180, 34]);
  assert.equal(calls[2][0], 'stroke');
  assert.equal(calls[2][1].color, '#48d597');
  assert.equal(calls[2][1].width, 14);
  assert.equal(calls[2][1].alpha, 0.42);
  assert.match(rendererSource, /drawQuizAnswerGlow\(runtime\)/u, 'updateQuizzes must use the runtime-safe glow renderer');
});
