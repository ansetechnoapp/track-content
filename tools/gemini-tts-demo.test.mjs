import test from 'node:test';
import assert from 'node:assert/strict';
import { decodeAudioDataUrl, parseArgs, readWavHeader, validateFields } from './gemini-tts-demo.mjs';

function fakeWav(samples, sampleRate = 24000) {
  const data = Buffer.alloc(samples * 2);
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

test('validateFields measures bytes, not characters', () => {
  assert.doesNotThrow(() => validateFields({ text: 'Bonjour.', style: 'calm' }));
  assert.throws(() => validateFields({ text: '   ', style: '' }), /vide/);
  assert.throws(() => validateFields({ text: 'é'.repeat(2001), style: '' }), /plafonne à 4000|plafonne à 4 000|octets/);
  assert.throws(() => validateFields({ text: 'ok', style: 'a'.repeat(4001) }), /style/);
});

test('decodeAudioDataUrl accepts the page data URL and rejects anything else', () => {
  const wav = fakeWav(480);
  const decoded = decodeAudioDataUrl(`data:audio/wav;base64,${wav.toString('base64')}`);
  assert.equal(decoded.length, wav.length);
  assert.equal(decoded.toString('latin1', 0, 4), 'RIFF');
  assert.throws(() => decodeAudioDataUrl('blob:https://example.test/abc'), /data URL WAV/);
  assert.throws(() => decodeAudioDataUrl('data:audio/mpeg;base64,AAAA'), /data URL WAV/);
  assert.throws(() => decodeAudioDataUrl(''), /aucune source/);
});

test('readWavHeader reports format and duration', () => {
  const wav = fakeWav(48000);
  const format = readWavHeader(wav);
  assert.equal(format.sampleRate, 24000);
  assert.equal(format.channels, 1);
  assert.equal(format.bitsPerSample, 16);
  assert.equal(format.durationSeconds, 2);
  assert.throws(() => readWavHeader(Buffer.from('not a wav at all, definitely not')), /RIFF\/WAVE/);
});

test('parseArgs requires an explicit user authorization', () => {
  assert.throws(
    () => parseArgs(['--text', 'a.txt', '--output', 'out.wav']),
    /user-authorization/,
  );
  assert.throws(
    () => parseArgs(['--text', 'a.txt', '--output', 'out.wav', '--user-authorization', 'peut-etre']),
    /demande-explicite/,
  );
  const parsed = parseArgs([
    '--text', 'a.txt', '--output', 'out.wav', '--user-authorization', 'demande-explicite', '--dry-run',
  ]);
  assert.equal(parsed.dryRun, true);
  assert.equal(parsed.authorization, 'demande-explicite');
});

test('parseArgs refuses unknown flags and valueless options', () => {
  assert.throws(() => parseArgs(['--text', 'a.txt', '--output', 'out.wav', '--user-authorization', 'demande-explicite', '--inconnu']), /Option inconnue/);
  assert.throws(() => parseArgs(['--text', 'a.txt', '--output', '--user-authorization', 'demande-explicite']), /attend une valeur/);
});

test('registry boolean values control dry run and capture independently', () => {
  const base = ['--text', 'a.txt', '--output', 'out.wav', '--user-authorization', 'demande-explicite'];
  const parsed = parseArgs([...base, '--dry-run', 'true', '--capture-only', 'false']);
  assert.equal(parsed.dryRun, true);
  assert.equal(parsed.captureOnly, false);
  const reverse = parseArgs([...base, '--dry-run', 'false', '--capture-only', 'true']);
  assert.equal(reverse.dryRun, false);
  assert.equal(reverse.captureOnly, true);
});
