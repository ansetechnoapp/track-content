import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { chunkSpeechText, main } from './gemini-tts-runner.mjs';

function fakeWav(samples, sampleRate = 24000) {
  const data = Buffer.alloc(samples * 2);
  for (let i = 0; i < samples; i += 1) data.writeInt16LE((i % 32000) - 16000, i * 2);
  const header = Buffer.alloc(44);
  header.write('RIFF', 0, 'latin1');
  header.writeUInt32LE(36 + data.length, 4);
  header.write('WAVE', 8, 'latin1');
  header.write('fmt ', 12, 'latin1');
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(sampleRate, 24);
  header.writeUInt32LE(sampleRate * 2, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write('data', 36, 'latin1');
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

async function fixture(text) {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-content-gemini-tts-'));
  const input = path.join(root, 'narration.txt');
  const output = path.join(root, 'voix-off.wav');
  await writeFile(input, text);
  return { input, output };
}

const sentences = Array.from({ length: 60 }, (_, i) => `Ceci est la phrase numero ${i + 1} du script de narration.`).join(' ');

const AUTH = ['--user-authorization', 'demande-explicite'];

test('chunkSpeechText cuts on sentence boundaries without losing text', () => {
  const chunks = chunkSpeechText(sentences, 600);
  assert.ok(chunks.length > 3);
  for (const chunk of chunks) {
    assert.ok(chunk.length <= 600, chunk.length);
    assert.ok(chunk.endsWith('.'), chunk);
  }
  assert.equal(chunks.join(' '), sentences);
});

test('chunkSpeechText rejects empty narration and unusable budgets', () => {
  assert.throws(() => chunkSpeechText('   ', 600), /vide/);
  assert.throws(() => chunkSpeechText('a.', 50), /entre 200 et 20 000/);
});

test('dry-run plans chunks without touching the network', async () => {
  globalThis.fetch = () => { throw new Error('le dry-run ne doit pas appeler le réseau'); };
  try {
    const { input } = await fixture(sentences);
    const report = await main([
      '--input', input, '--output', path.join(os.tmpdir(), 'unused.wav'),
      '--voice', 'Kore', '--max-chars-per-chunk', '600', '--dry-run', ...AUTH,
    ]);
    assert.equal(report.dryRun, true);
    assert.equal(report.chunks, chunkSpeechText(sentences, 600).length);
  } finally {
    delete globalThis.fetch;
  }
});

test('main assembles one WAV per chunk and never leaks the key', async () => {
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url, body: JSON.parse(init.body), key: init.headers['x-goog-api-key'] });
    return {
      ok: true, status: 200,
      text: async () => JSON.stringify({
        steps: [{ type: 'model_output', content: [{ type: 'audio', data: fakeWav(48000).toString('base64') }] }],
      }),
    };
  };
  process.env.GEMINI_API_KEY = 'cle-de-test';
  try {
    const { input, output } = await fixture(sentences);
    const report = await main([
      '--input', input, '--output', output, '--voice', 'Kore',
      '--style', 'calm and documentary', '--max-chars-per-chunk', '600', ...AUTH,
    ]);
    const expectedChunks = chunkSpeechText(sentences, 600).length;
    assert.equal(calls.length, expectedChunks);
    assert.equal(report.chunks, expectedChunks);
    assert.equal(report.wordCues, false);
    assert.equal(report.durationSeconds, expectedChunks * 2);
    assert.equal(calls[0].body.generation_config.speech_config[0].voice, 'Kore');
    assert.equal(calls[0].body.input[0].content[0].annotations[0].style, 'calm and documentary');

    const bytes = await readFile(output);
    assert.equal(bytes.toString('latin1', 0, 4), 'RIFF');
    assert.equal(bytes.toString('latin1', 8, 12), 'WAVE');
    assert.equal(bytes.readUInt32LE(4), bytes.length - 8);
    assert.equal(bytes.readUInt32LE(40), bytes.length - 44);
    assert.doesNotMatch(JSON.stringify(report), /cle-de-test/);
  } finally {
    delete globalThis.fetch;
    delete process.env.GEMINI_API_KEY;
  }
});

test('main stops before any request when the API key is absent', async () => {
  let reached = false;
  globalThis.fetch = async () => { reached = true; throw new Error('unreachable'); };
  delete process.env.GEMINI_API_KEY;
  try {
    const { input, output } = await fixture(sentences);
    await assert.rejects(
      main(['--input', input, '--output', output, '--voice', 'Kore', ...AUTH]),
      /GEMINI_API_KEY/,
    );
    assert.equal(reached, false);
  } finally {
    delete globalThis.fetch;
  }
});

test('headerless PCM is refused instead of re-wrapped at an assumed sample rate', async () => {
  globalThis.fetch = async () => ({
    ok: true, status: 200,
    text: async () => JSON.stringify({
      steps: [{ type: 'model_output', content: [{ type: 'audio', data: fakeWav(48000).subarray(44).toString('base64') }] }],
    }),
  });
  process.env.GEMINI_API_KEY = 'cle-de-test';
  try {
    const { input, output } = await fixture('Une phrase courte.');
    await assert.rejects(
      main(['--input', input, '--output', output, '--voice', 'Kore', ...AUTH]),
      /RIFF\/WAVE/,
    );
  } finally {
    delete globalThis.fetch;
    delete process.env.GEMINI_API_KEY;
  }
});

test('an explicit user authorization is required before anything leaves the machine', async () => {
  let reached = false;
  globalThis.fetch = async () => { reached = true; throw new Error('unreachable'); };
  process.env.GEMINI_API_KEY = 'cle-de-test';
  try {
    const { input, output } = await fixture(sentences);
    await assert.rejects(
      main(['--input', input, '--output', output, '--voice', 'Kore']),
      /user-authorization/,
    );
    await assert.rejects(
      main(['--input', input, '--output', output, '--voice', 'Kore', '--user-authorization', 'j-ai-envie']),
      /user-authorization/,
    );
    assert.equal(reached, false);
  } finally {
    delete globalThis.fetch;
    delete process.env.GEMINI_API_KEY;
  }
});

test('the registry form --dry-run <true|false> is honored', async () => {
  let reached = false;
  globalThis.fetch = async () => { reached = true; throw new Error('unreachable'); };
  delete process.env.GEMINI_API_KEY;
  try {
    const { input, output } = await fixture(sentences);
    const planned = await main(['--input', input, '--output', output, '--voice', 'Kore', '--dry-run', 'true', ...AUTH]);
    assert.equal(planned.dryRun, true);
    await assert.rejects(
      main(['--input', input, '--output', output, '--voice', 'Kore', '--dry-run', 'false', ...AUTH]),
      /GEMINI_API_KEY/,
    );
    assert.equal(reached, false);
  } finally {
    delete globalThis.fetch;
  }
});
