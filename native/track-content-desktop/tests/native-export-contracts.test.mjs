/**
 * Contrats de l'export natif, vérifiés sur les vrais outils : FFmpeg embarqué, page de scène et pilote Edge.
 * Le découpage en segments et le graphe audio exact sont couverts par les tests Rust de `native_export`.
 */
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test, { after, before } from 'node:test';
import { renderOutputDimensions, validateEncodedDimensions, validateRenderSourceDimensions } from '../../../tools/render-dimensions.mjs';
import { RUNTIMES_DIR, TO_MASTER, ffmpeg, ffprobe, measureLoudness, openStagePage, readPng } from './helpers/native-export.mjs';

const [WIDTH, HEIGHT] = [320, 180];
const SECOND = 1_000_000;
let folder;

before(() => { folder = fs.mkdtempSync(path.join(os.tmpdir(), 'tc-export-contracts-')); });
after(() => fs.rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }));
const file = (name) => path.join(folder, name);

// --- Dimensions --------------------------------------------------------------------------------

test('les tailles d’aperçu restent paires, sans agrandir ni déformer la source', () => {
  const sizes = [
    [[1920, 1080], [640, 360]],
    [[1080, 1920], [360, 640]],
    [[240, 426], [240, 426]],
  ];
  for (const [source, expected] of sizes) {
    const { width, height } = renderOutputDimensions(...source, true);
    assert.deepEqual([width, height], expected, `source ${source.join('×')}`);
  }
  const odd = renderOutputDimensions(1081, 1921, true);
  assert.ok(odd.width % 2 === 0 && odd.height % 2 === 0 && Math.min(odd.width, odd.height) <= 360);
  assert.deepEqual(validateEncodedDimensions(1920, 1080), { width: 1920, height: 1080 });
});

test('les tailles impossibles sont refusées avant tout rendu', () => {
  for (const [width, height] of [[0, 1080], [1920, 8194]]) {
    assert.throws(() => validateRenderSourceDimensions(width, height), /entre 1 et 8192/u);
  }
  assert.throws(() => renderOutputDimensions(8192, 2, true), /ratio source/u);
  assert.throws(() => validateEncodedDimensions(1921, 1080), /paires/u);
});

// --- FFmpeg embarqué ---------------------------------------------------------------------------

test('le FFmpeg embarqué fournit chaque filtre et encodeur de l’export', () => {
  const names = (option) => new Set(String(ffmpeg([option]).stdout).split('\n').map((line) => line.trim().split(/\s+/)[1]));
  const filters = names('-filters');
  const missing = [
    'adelay', 'afade', 'alimiter', 'amix', 'apad', 'asetnsamples', 'atempo', 'atrim', 'crop', 'ebur128', 'fps', 'gblur',
    'hflip', 'loop', 'loudnorm', 'lut3d', 'lutyuv', 'overlay', 'pad', 'scale', 'setparams', 'settb', 'split', 'tpad', 'volume',
  ].filter((name) => !filters.has(name));
  assert.deepEqual(missing, [], 'filtres absents');
  const encoders = names('-encoders');
  assert.ok(encoders.has('aac'), 'encodeur AAC absent');
  assert.ok(encoders.has('libopenh264') || encoders.has('libx264'), 'aucun encodeur H.264 logiciel de repli');
});

const SOFTWARE_H264 = ['-c:v', 'libopenh264', '-b:v', '2M', '-g', '30', '-pix_fmt', 'yuv420p'];
const COLOR_TAGS = ['-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv'];

test('des segments au même profil s’assemblent par copie, à l’image près', () => {
  const colors = ['red', 'lime', 'blue'];
  const list = ['ffconcat version 1.0'];
  colors.forEach((color, index) => {
    const segment = file(`segment-${index}.mp4`);
    ffmpeg(['-loglevel', 'error', '-f', 'lavfi', '-i', `color=c=${color}:s=${WIDTH}x${HEIGHT}:r=30`,
      '-filter_complex', `[0:v]format=gbrp,${TO_MASTER}[v]`, '-map', '[v]', '-frames:v', '20',
      ...SOFTWARE_H264, ...COLOR_TAGS, '-video_track_timescale', '30000', segment]);
    list.push(`file '${segment.replaceAll('\\', '/')}'`, 'duration 0.666667');
  });
  fs.writeFileSync(file('segments.txt'), list.join('\n'));
  const joined = file('assemble.mp4');
  ffmpeg(['-loglevel', 'error', '-f', 'concat', '-safe', '0', '-i', file('segments.txt'), '-c', 'copy', joined]);

  const [video] = ffprobe(joined, '-count_frames').streams;
  assert.equal(Number(video.nb_read_frames), 60);
  assert.deepEqual([video.color_space, video.color_primaries, video.color_transfer, video.color_range], ['bt709', 'bt709', 'bt709', 'tv']);
  ffmpeg(['-v', 'error', '-xerror', '-i', joined, '-f', 'null', '-']);

  // Dernière image d'un segment puis première du suivant : ni image perdue, ni image doublée.
  const pixels = ffmpeg(['-loglevel', 'error', '-i', joined, '-vf', "select='eq(n,19)+eq(n,20)+eq(n,39)+eq(n,40)',scale=1:1,format=rgb24",
    '-fps_mode', 'passthrough', '-f', 'rawvideo', 'pipe:1']).stdout;
  const strongest = [0, 1, 2, 3].map((index) => {
    const pixel = [...pixels.subarray(index * 3, index * 3 + 3)];
    return pixel.indexOf(Math.max(...pixel));
  });
  assert.deepEqual(strongest, [0, 1, 1, 2]);
});

test('enveloppe, effacement sous la voix et deux passes loudnorm donnent −14 LUFS', () => {
  const mix = file('mix.wav');
  // Même forme que `audio_master.rs` : niveau relu par blocs de 256 valeurs, somme sans renormaliser.
  ffmpeg(['-loglevel', 'error', '-f', 'lavfi', '-i', 'sine=frequency=220:sample_rate=48000:duration=8',
    '-f', 'lavfi', '-i', 'sine=frequency=880:sample_rate=48000:duration=3', '-filter_complex',
    "[0:a:0]aformat=sample_fmts=fltp:channel_layouts=stereo,asetnsamples=n=256:p=0,volume='if(lt(t,2),1,if(lt(t,2.12),1+(-6)*(t-2),if(lt(t,5),0.28,if(lt(t,5.35),0.28+(2.057)*(t-5),1))))':eval=frame,adelay=0S:all=1[a0];"
    + '[1:a:0]aformat=sample_fmts=fltp:channel_layouts=stereo,volume=0.8,adelay=96000S:all=1[a1];'
    + '[a0][a1]amix=inputs=2:duration=longest:dropout_transition=0:normalize=0,apad=whole_dur=8,atrim=duration=8[mix]',
    '-map', '[mix]', '-c:a', 'pcm_f32le', '-ar', '48000', mix]);

  const level = (start, duration, frequency) => {
    const log = String(ffmpeg(['-ss', String(start), '-t', String(duration), '-i', mix, '-af', `bandpass=f=${frequency}:w=60,volumedetect`, '-f', 'null', '-']).stderr);
    return Number(/mean_volume: (-?[\d.]+) dB/.exec(log)[1]);
  };
  const drop = level(0.5, 1, 220) - level(3, 1, 220);
  assert.ok(Math.abs(drop - 11.06) < 0.5, `la musique baisse de ${drop.toFixed(2)} dB au lieu de 11`);

  const target = 'I=-14:TP=-1:LRA=11';
  const log = String(ffmpeg(['-i', mix, '-af', `loudnorm=${target}:print_format=json`, '-f', 'null', '-']).stderr);
  const m = JSON.parse(log.slice(log.lastIndexOf('{'), log.lastIndexOf('}') + 1));
  const master = file('maitre.m4a');
  ffmpeg(['-loglevel', 'error', '-i', mix, '-af',
    `loudnorm=${target}:measured_I=${m.input_i}:measured_TP=${m.input_tp}:measured_LRA=${m.input_lra}:measured_thresh=${m.input_thresh}:offset=${m.target_offset}:linear=true,aresample=48000`,
    '-c:a', 'aac', '-b:a', '192k', '-ar', '48000', '-ac', '2', master]);
  const { integrated, truePeak } = measureLoudness(master);
  assert.ok(Math.abs(integrated + 14) <= 0.5, `sonie ${integrated} LUFS`);
  assert.ok(truePeak <= -1, `crête ${truePeak} dBTP`);
});

// --- Page de scène et pilote Edge --------------------------------------------------------------

const track = (id, extra = {}) => ({ track_id: id, name: id, locked: false, visible: true, muted: false, ...extra });

function composition(extra) {
  return {
    schema_version: 1, composition_id: 'contrat', project_id: 'contrat', revision: 1, name: 'Contrat',
    width: WIDTH, height: HEIGHT, fps_num: 30, fps_den: 1, render_engine: 'native_unified',
    assets: [], tracks: [track('haut'), track('bas')], keyframes: [], video_clips: [], image_clips: [],
    text_clips: [], graphic_clips: [], quiz_clips: [], audio_clips: [], image_sequencers: [], ...extra,
  };
}

const text = (id, trackId, startUs, durationUs) => ({
  clip_id: id, track_id: trackId, start_us: startUs, duration_us: durationUs, text: 'BONJOUR', font_size_px: 40,
  color_hex: '#ffffff', x_percent: 50, y_percent: 50, alignment: 'center', bold: true, box_style: null,
});

const job = (comp, extra = {}) => ({
  composition: comp, mode: 'overlay', startFrame: 0, endFrame: 30, outputWidth: WIDTH, outputHeight: HEIGHT,
  baseClipId: null, assetUrls: {}, videoFrames: {}, codeMotionRuntimes: {}, ...extra,
});

/** Découpe la sortie binaire du pilote en paquets. */
function packets(bytes) {
  const out = [];
  for (let at = 0; at < bytes.length;) {
    assert.equal(bytes.toString('latin1', at, at + 4), 'TCF1', 'en-tête de paquet');
    const length = bytes.readUInt32LE(at + 13);
    out.push({
      type: bytes.readUInt8(at + 4),
      start: bytes.readUInt32LE(at + 5),
      duration: bytes.readUInt32LE(at + 9),
      payload: bytes.subarray(at + 17, at + 17 + length),
    });
    at += 17 + length;
  }
  return out;
}

async function runWorker(jobs) {
  const child = spawn(process.execPath, [path.join(RUNTIMES_DIR, 'tc-osr-overlay-worker.mjs')], { windowsHide: true, stdio: ['pipe', 'pipe', 'inherit'] });
  const chunks = [];
  child.stdout.on('data', (chunk) => chunks.push(chunk));
  jobs.forEach((entry, index) => {
    const jobPath = file(`travail-${index}.json`);
    fs.writeFileSync(jobPath, JSON.stringify(entry));
    child.stdin.write(`${JSON.stringify({ jobPath })}\n`);
  });
  child.stdin.end();
  const code = await new Promise((resolve) => child.once('close', resolve));
  assert.equal(code, 0);
  return packets(Buffer.concat(chunks));
}

test('le pilote Edge peint par paliers, garde la transparence et survit à un segment illisible', { timeout: 120_000 }, async () => {
  const still = composition({ text_clips: [text('titre', 'haut', 0, SECOND / 2)] });
  const broken = composition({
    assets: [{ asset_id: 'absente', kind: 'image', name: 'absente', path: 'C:/absente.png', sha256: '0'.repeat(64), duration_us: SECOND, width: 10, height: 10 }],
    image_clips: [{ clip_id: 'image', asset_id: 'absente', track_id: 'bas', start_us: 0, duration_us: SECOND }],
  });
  const moving = composition({
    text_clips: [text('titre', 'haut', 0, SECOND)],
    keyframes: [0, 9].map((frame) => ({ keyframe_id: `k${frame}`, clip_id: 'titre', property: 'position_x', frame, value: frame * 4, interpolation: { kind: 'linear' } })),
  });
  const got = await runWorker([
    job(still),
    job(broken, { mode: 'full', assetUrls: { absente: 'file:///C:/absente.png' } }),
    job(moving),
  ]);
  const ends = got.map((packet, index) => (packet.type >= 2 ? index : -1)).filter((index) => index >= 0);
  assert.deepEqual(ends.map((index) => got[index].type), [2, 3, 2], 'fin, erreur, fin');
  assert.match(got[ends[1]].payload.toString('utf8'), /Image illisible/u);

  const first = got.slice(0, ends[0]);
  assert.deepEqual(first.map(({ start, duration }) => [start, duration]), [[0, 15], [15, 15]], 'texte fixe puis vide');
  const shown = readPng(first[0].payload, WIDTH);
  assert.equal(shown.at(0, 0)[3], 0, 'le calque doit rester transparent hors du texte');
  const middle = Array.from({ length: WIDTH }, (_, x) => shown.at(x, HEIGHT / 2)[3]);
  assert.ok(middle.some((alpha) => alpha === 255), 'le texte doit être opaque');

  const last = got.slice(ends[1] + 1, ends[2]);
  assert.equal(last.length, 10, 'dix positions distinctes, puis un palier');
  assert.equal(last.at(-1).duration, 21);
  assert.equal(last.reduce((total, packet) => total + packet.duration, 0), 30);
});

test('la page empile les pistes du bas vers le haut et ignore ce qui est masqué ou désactivé', { timeout: 60_000 }, async () => {
  const images = Object.fromEntries(['red', 'blue'].map((color) => {
    const image = file(`${color}.png`);
    ffmpeg(['-loglevel', 'error', '-f', 'lavfi', '-i', `color=c=${color}:s=${WIDTH}x${HEIGHT}`, '-frames:v', '1', image]);
    return [color, `file:///${image.replaceAll('\\', '/')}`];
  }));
  const stacked = (extra) => composition({
    assets: Object.keys(images).map((id) => ({ asset_id: id, kind: 'image', name: id, path: `C:/${id}.png`, sha256: '0'.repeat(64), duration_us: SECOND, width: WIDTH, height: HEIGHT })),
    image_clips: [
      { clip_id: 'dessus', asset_id: 'red', track_id: 'haut', start_us: 0, duration_us: SECOND },
      { clip_id: 'dessous', asset_id: 'blue', track_id: 'bas', start_us: 0, duration_us: SECOND },
    ],
    ...extra,
  });
  const page = await openStagePage(WIDTH, HEIGHT);
  try {
    const color = async (comp) => {
      await page.setJob(job(comp, { mode: 'full', assetUrls: images }));
      const [r, , b] = readPng(await page.paint(0), WIDTH).at(WIDTH / 2, HEIGHT / 2);
      return r > 200 ? 'red' : b > 200 ? 'blue' : 'fond';
    };
    assert.equal(await color(stacked()), 'red');
    assert.equal(await color(stacked({ tracks: [track('haut', { visible: false }), track('bas')] })), 'blue');
    assert.equal(await color(stacked({ disabled_clip_ids: ['dessus', 'dessous'] })), 'fond');
  } finally {
    await page.close();
  }
});
