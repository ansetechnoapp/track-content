/**
 * Gate WYSIWYG de l'export natif : un vrai export Desktop, comparé à la page de scène de l'aperçu.
 *
 * Lancer : node --test native/track-content-desktop/tests/native-export-parity-e2e.mjs
 * (exige `pnpm build` et un binaire Desktop à jour). Profil, base et médias sont jetables.
 *
 * Deux montages : la lumière et la caméra agissent sur toute la durée d'un montage, donc elles
 * imposeraient la classe C partout et le premier ne montrerait plus la suite A → B → C → A.
 */
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import test from 'node:test';
import { EXACT_RGB, TO_MASTER, ffmpeg, ffprobe, measureLoudness, openStagePage } from './helpers/native-export.mjs';
import { PROJECT_ID, sleep, startSession } from './helpers/ui-v2-fixture.mjs';

const [WIDTH, HEIGHT, FPS, FRAMES] = [1920, 1080, 30, 360];
const MIN_SSIM = 0.995;
/** Écart de couleur moyen toléré par zone, sur 255 : le SSIM voit mal une teinte décalée partout. */
const MAX_COLOR_SHIFT = 4;
/** Un instant au moins par famille d'éléments, dans chaque classe de segment. */
const INSTANTS = [
  [15, 'plan seul à 1,25×'],
  [62, 'plan seul à 1,25×, plus loin'],
  [100, 'texte mot à mot, contour, ombre et cadre'],
  [122, 'quiz sur un plan'],
  [135, 'fondu enchaîné, au milieu'],
  [147, 'LUT teal_orange, tracé vectoriel et motif'],
  [178, 'séquenceur d’images et calque d’étalonnage'],
  [195, 'volet vers la scène vivante'],
  [230, 'scène vivante retouchée et quiz'],
  [300, 'dernier plan seul'],
];
const us = (seconds) => Math.round(seconds * 1_000_000);

// --- Médias et montages ------------------------------------------------------------------------

const SOURCE_VIDEO = ['-c:v', 'libopenh264', '-b:v', '30M', '-maxrate', '40M', '-g', '30',
  '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv'];

function makeMedia(folder) {
  const make = (name, input, args) => {
    const file = path.join(folder, name);
    ffmpeg(['-loglevel', 'error', '-f', 'lavfi', '-i', input, ...args, file]);
    return file;
  };
  const video = (name, input, seconds) =>
    make(name, input, ['-filter_complex', `[0:v]format=gbrp,${TO_MASTER}[v]`, '-map', '[v]', '-t', String(seconds), ...SOURCE_VIDEO]);
  const image = (name, input) => make(name, input, ['-frames:v', '1']);
  const size = `s=${WIDTH}x${HEIGHT}:r=${FPS}`;
  return {
    mire: video('mire.mp4', `testsrc2=${size}`, 8),
    degrade: video('degrade.mp4', `gradients=${size}:c0=0x203a70:c1=0xe09040:nb_colors=2:seed=7:speed=0.03`, 4),
    compteur: video('compteur.mp4', `testsrc=${size}`, 6),
    photoA: image('photo-a.png', `gradients=s=1600x900:c0=0x105040:c1=0xd0e060:nb_colors=2:seed=3`),
    photoB: image('photo-b.png', `gradients=s=900x900:c0=0x601030:c1=0xf0a0c0:nb_colors=2:seed=5`),
    voix: make('voix.wav', "aevalsrc='0.35*sin(2*PI*190*t)*(0.55+0.45*sin(2*PI*3*t))+0.08*sin(2*PI*950*t)':s=48000:d=7", []),
    musique: make('musique.wav', "aevalsrc='0.2*sin(2*PI*220*t)+0.15*sin(2*PI*331*t)|0.2*sin(2*PI*220*t)+0.15*sin(2*PI*277*t)':s=44100:d=12", []),
    impact: make('impact.wav', "aevalsrc='0.8*exp(-9*t)*sin(2*PI*70*t)':s=48000:d=0.6", []),
  };
}

function asset(id, file) {
  const audio = file.endsWith('.wav');
  const video = file.endsWith('.mp4');
  const probe = ffprobe(file);
  const picture = probe.streams.find((stream) => stream.codec_type === 'video');
  return {
    asset_id: id,
    kind: audio ? 'audio' : video ? 'video' : 'image',
    name: path.basename(file),
    path: file,
    sha256: createHash('sha256').update(fs.readFileSync(file)).digest('hex'),
    duration_us: audio || video ? us(Number(probe.format.duration)) : us(5),
    width: picture?.width ?? 0,
    height: picture?.height ?? 0,
    fps_num: video ? FPS : 0,
    fps_den: 1,
  };
}

const track = (id) => ({ track_id: id, name: id, locked: false, visible: true, muted: false });
const videoClip = (id, assetId, start, end, sourceIn = 0) => ({
  clip_id: id, asset_id: assetId, track_id: 'videos', start_us: us(start), source_in_us: us(sourceIn), duration_us: us(end - start),
});
const audioClip = (id, kind, start, duration, gain) => ({
  clip_id: id, asset_id: id, track_id: `piste-${id}`, kind, start_us: us(start), source_in_us: 0, duration_us: us(duration), gain,
  fade_in_us: us(0.05), fade_out_us: us(0.1),
});
const grade = (values) => ({
  lut_preset: null, exposure: 0, contrast: 0, saturation: 0, temperature: 0, highlights: 0, shadows: 0, vignette: 0, fade: 0, intensity: 1, ...values,
});
const textClip = (values) => ({
  track_id: 'textes', alignment: 'center', bold: true, box_style: null, color_hex: '#ffffff', x_percent: 50, y_percent: 50, ...values,
});

/** 12 secondes : A (3 s), B, C (fondu), B, C (volet), B, puis A (3 s). `scene` vient de Motion Craft. */
function mainMontage(base, assets, scene) {
  return {
    ...base,
    width: WIDTH, height: HEIGHT, aspect_ratio: null, fps_num: FPS, fps_den: 1,
    tracks: ['textes', 'motifs', 'traces', 'quiz', 'sequences', 'videos', 'piste-voix', 'piste-musique', 'piste-impact'].map(track),
    assets: [...assets, scene.asset],
    video_clips: [
      videoClip('plan-mire', 'mire', 0, 4.5, 0.4),
      videoClip('plan-degrade', 'degrade', 4.5, 6.5, 0.5),
      { ...scene.clip, track_id: 'videos', start_us: us(6.5), duration_us: us(2), source_in_us: 0 },
      videoClip('plan-compteur', 'compteur', 8.5, 12, 1),
    ],
    video_playback_rates: { 'plan-mire': 1.25 },
    text_clips: [textClip({ clip_id: 'titre', start_us: us(3), duration_us: us(1), text: 'QUATRE MOTS BIEN VISIBLES', font_size_px: 92, y_percent: 40 })],
    graphic_clips: [
      { clip_id: 'motif', track_id: 'motifs', start_us: us(4.8), duration_us: us(1.4), label: 'Motif', color_hex: '#7dd3fc', x_percent: 15, y_percent: 55,
        box_style: { width_percent: 22, height_percent: 40, procedural_pattern: 'neural_network_mesh' } },
      { clip_id: 'trace', track_id: 'traces', start_us: us(4.8), duration_us: us(1.4), label: 'Tracé', color_hex: '#facc15', x_percent: 85, y_percent: 50,
        box_style: { width_percent: 24, height_percent: 40, vector_rig: { version: 1, elements: [
          { kind: 'path', d: 'M5 80 C 25 10, 60 95, 95 20', stroke: 'accent', stroke_width: 6, trim_end: { from: 0, to: 1, phase: 'intro', easing: 'ease_out' } },
          { kind: 'circle', cx: 50, cy: 50, r: { from: 4, to: 14, phase: 'progress' }, fill: 'accent' },
        ] } } },
    ],
    quiz_clips: [{
      clip_id: 'quiz', track_id: 'quiz', start_us: us(4), duration_us: us(5), background_color: '#12182d', accent_color: '#f8c84e', secondary_color: '#ee5b4d',
      cta_text: 'Ta réponse ?', customized: false, clue_asset_id: null,
      draft: { version: 1, templateId: 'africa-flags-mosaic', countryId: 'ghana', title: 'Quiz de parité', hook: 'Tu reconnais ce drapeau ?',
        question: 'Quel pays correspond ?', options: ['Ghana', 'Mali', 'Sénégal'], correctIndex: 0, explanation: 'Une étoile noire.', durationSeconds: 5, updatedAt: '2026-01-01T00:00:00Z' },
    }],
    image_sequencers: [{
      instance_id: 'sequence', track_id: 'sequences', start_us: us(5.8), duration_us: us(0.5), layout: 'split_compare', pacing_mode: 'equal_duration',
      cadence_us: us(0.25), motion_style: 'none', transition_style: 'none', effect_style: 'none', accent_color: '#ef476f', is_collapsed: true,
      slots: ['photoA', 'photoB'].map((id, index) => ({ slot_id: `case-${index}`, index, asset_id: id, custom_label: '', duration_us: us(0.25), crop_mode: 'cover', manual_timing: false })),
    }],
    audio_clips: [audioClip('voix', 'voiceover', 1, 7, 1), audioClip('musique', 'music', 0, 12, 0.7), audioClip('impact', 'effect', 6.5, 0.6, 0.9)],
    clip_transitions: [
      { transition_id: 'fondu', from_clip_id: 'plan-mire', to_clip_id: 'plan-degrade', track_id: 'videos', kind: 'cross_dissolve', duration_us: us(0.4) },
      { transition_id: 'volet', from_clip_id: 'plan-degrade', to_clip_id: scene.clip.clip_id, track_id: 'videos', kind: 'wipe_left', duration_us: us(0.4) },
    ],
    clip_color_grades: { 'plan-degrade': grade({ lut_preset: 'teal_orange', contrast: 0.22, saturation: 0.18, temperature: 0.16, highlights: 0.12, shadows: -0.14, vignette: 0.2 }) },
    adjustment_layers: [{ layer_id: 'reglage', name: 'Réglage', start_us: us(5), duration_us: us(1.5), enabled: true, grade: grade({ exposure: 0.12, contrast: 0.1 }) }],
    motion_craft_recipes: scene.recipes,
    text_audio: {
      ...base.text_audio,
      treatments: [{
        clip_id: 'titre', role: 'graphic', font_weight: 800, line_height: 1.1, letter_spacing_px: 1, max_width_percent: 84, wrap: true,
        outline: { color_hex: '#0b1220', width_px: 5 }, shadow: { color_hex: '#000000', blur_px: 12, offset_x_px: 0, offset_y_px: 6 },
        frame: { color_hex: '#facc15', width_px: 4, padding_px: 24, radius_px: 14 },
      }],
      animations: [{
        animation_id: 'mots', clip_id: 'titre', target: 'block', recipe: 'word_reveal',
        keys: [[0, 0], [20, 1]].map(([frame, value]) => ({ property: 'reveal_progress', frame, value, interpolation: 'linear' })),
      }],
      audio: [{
        clip_id: 'musique', envelope: [{ time_us: 0, gain: 1 }, { time_us: us(12), gain: 0.8 }],
        ducking: { voice_clip_ids: ['voix'], target_gain: 0.28, attack_us: 120_000, release_us: 350_000 },
      }],
    },
  };
}

/** 2 secondes en classe C : caméra 2.5D, profondeur et lumière animée. */
function litMontage(base, assets) {
  return {
    ...base,
    width: WIDTH, height: HEIGHT, aspect_ratio: null, fps_num: FPS, fps_den: 1,
    tracks: ['textes', 'videos'].map(track),
    assets: assets.filter((entry) => entry.asset_id === 'degrade'),
    video_clips: [videoClip('plan', 'degrade', 0, 2)],
    text_clips: [textClip({ clip_id: 'titre', start_us: 0, duration_us: us(2), text: 'CAMÉRA', font_size_px: 140 })],
    clip_stage_meta: { titre: { role: 'title', z_depth: 0.5 }, plan: { role: 'background', z_depth: -0.5 } },
    stage_camera: {
      focus_mode: { mode: 'all_sharp' }, aperture: 0.45, unified_easing: 'smooth',
      keyframes: [{ frame: 0, pan_x: 0, pan_y: 0, zoom: 1, tilt_deg: 0 }, { frame: 59, pan_x: 6, pan_y: -3, zoom: 1.15, tilt_deg: 1 }],
    },
    stage_lights: [{
      light_id: 'cle', name: 'Clé', preset: 'warm_key', color_hex: '#ffb366', intensity: 0.65, radius_percent: 46, softness: 0.6, blend_mode: 'screen', enabled: true, unified_easing: 'smooth',
      keyframes: [{ frame: 0, x_percent: 25, y_percent: 25 }, { frame: 59, x_percent: 75, y_percent: 40 }],
    }],
  };
}

// --- Desktop -----------------------------------------------------------------------------------

function database(session, action) {
  const db = new DatabaseSync(path.join(session.profile.data, 'track-content.db'));
  try {
    db.exec('PRAGMA busy_timeout = 10000');
    return action(db);
  } finally {
    db.close();
  }
}

const readComposition = (session, id) => database(session, (db) => {
  const row = db.prepare('SELECT revision, payload_json FROM studio_compositions WHERE composition_id = ?').get(id);
  return { ...JSON.parse(row.payload_json), revision: Number(row.revision) };
});

/** Remplace le montage dans la base jetable ; Desktop le relit et le valide à l'export. */
const writeComposition = (session, composition) => database(session, (db) => {
  const next = { ...composition, revision: composition.revision + 1, updated_at_ms: Date.now() };
  const done = db.prepare('UPDATE studio_compositions SET revision = ?, payload_json = ?, updated_at_ms = ? WHERE composition_id = ?')
    .run(next.revision, JSON.stringify(next), next.updated_at_ms, next.composition_id);
  assert.equal(Number(done.changes), 1);
  return next;
});

function newMontage(session, name) {
  const { composition } = session.cli(['editing-studio', 'timeline', 'create'], { project_id: PROJECT_ID, name });
  return readComposition(session, composition.composition_id);
}

/** Vraie scène Motion Craft, avec une retouche humaine, cuite par Desktop. */
async function bakeLiveScene(session) {
  const workshop = newMontage(session, 'Scène');
  const rendered = await session.rpc('studio.motion.craft.render', {
    component: 'clean_typo_punch', compositionId: workshop.composition_id, durationSec: 2, fps: FPS, width: WIDTH, height: HEIGHT,
    params: { lines: ['SCÈNE', 'VIVANTE'] }, sceneOverrides: { elements: { line_1: { dy: -70 } }, added: [] }, insertOnTimeline: true,
  });
  const composition = readComposition(session, workshop.composition_id);
  const clip = composition.video_clips.find((entry) => entry.clip_id === rendered.insertedClipId);
  assert.ok(clip, 'scène vivante non insérée');
  return {
    clip,
    asset: composition.assets.find((entry) => entry.asset_id === clip.asset_id),
    recipes: composition.motion_craft_recipes,
  };
}

function findReceipt(folder, runId) {
  const name = fs.readdirSync(folder, { recursive: true }).find((entry) => {
    if (!String(entry).endsWith('.render.json')) return false;
    return JSON.parse(fs.readFileSync(path.join(folder, String(entry)), 'utf8')).runId === runId;
  });
  assert.ok(name, `reçu de l’export ${runId} introuvable`);
  return JSON.parse(fs.readFileSync(path.join(folder, String(name)), 'utf8'));
}

async function exportMontage(session, composition) {
  const started = Date.now();
  await session.rpc('studio.composition.export', { compositionId: composition.composition_id });
  let status;
  do {
    await sleep(150);
    status = await session.rpc('studio.composition.export_status');
    assert.ok(Date.now() - started < 600_000, `export trop long : ${status.message}`);
  } while (status.running || !status.runId);
  const elapsedMs = Date.now() - started;
  assert.equal(status.error, null, status.error);
  assert.ok(status.completedVersionId, `export non publié : ${status.message}`);
  const receipt = findReceipt(session.profile.data, status.runId);
  assert.equal(receipt.compositionRevision, composition.revision);
  return { file: receipt.renderedVideo.path, native: receipt.native, elapsedMs };
}

// --- Référence de l'aperçu ---------------------------------------------------------------------

/** Image source qu'un navigateur affiche à cet instant du montage (`mediaSourceSeconds` de l'aperçu). */
function sourceFrame(composition, clip, frame, available) {
  const timeUs = Math.ceil((frame * 1_000_000) / FPS - 1e-6);
  const rate = composition.video_playback_rates?.[clip.clip_id] ?? 1;
  const seconds = Math.max(0, ((timeUs - clip.start_us) * rate + clip.source_in_us) / 1_000_000);
  return Math.min(available - 1, Math.floor((seconds + 0.002) * FPS));
}

/** Extrait les images sources utiles, nommées comme la page les demande : numéro d'image du montage + 1. */
function extractSources(composition, frames, folder) {
  const sequences = {};
  for (const clip of composition.video_clips) {
    const { path: media } = composition.assets.find((entry) => entry.asset_id === clip.asset_id);
    const available = Number(ffprobe(media, '-count_frames').streams.find((stream) => stream.codec_type === 'video').nb_read_frames);
    const margin = us(0.5);
    const near = frames.filter((frame) => {
      const time = us(frame / FPS);
      return time >= clip.start_us - margin && time < clip.start_us + clip.duration_us + margin;
    });
    const wanted = near.map((frame) => [frame, sourceFrame(composition, clip, frame, available)]);
    const unique = [...new Set(wanted.map(([, source]) => source))].sort((a, b) => a - b);
    const prefix = path.join(folder, clip.clip_id.replace(/[^\w-]/g, '_'));
    if (unique.length > 0) {
      ffmpeg(['-loglevel', 'error', '-i', media, '-vf',
        `select='${unique.map((source) => `eq(n,${source})`).join('+')}',${EXACT_RGB}`,
        '-fps_mode', 'passthrough', `${prefix}-src-%d.png`]);
    }
    for (const [frame, source] of wanted) {
      fs.copyFileSync(`${prefix}-src-${unique.indexOf(source) + 1}.png`, `${prefix}-${String(frame + 1).padStart(6, '0')}.png`);
    }
    sequences[clip.clip_id] = { pattern: `${fileUrl(prefix)}-{n}.png`, firstFrame: 0, count: 1_000_000 };
  }
  return sequences;
}

const fileUrl = (file) => `file:///${encodeURI(file.replaceAll('\\', '/'))}`;

/** SSIM de chaque instant entre la page de scène et la même image décodée du MP4. */
async function compare(composition, video, frames, folder) {
  fs.mkdirSync(folder, { recursive: true });
  const page = await openStagePage(WIDTH, HEIGHT);
  try {
    await page.setJob({
      composition, mode: 'full', startFrame: 0, endFrame: FRAMES, outputWidth: WIDTH, outputHeight: HEIGHT, baseClipId: null,
      assetUrls: Object.fromEntries(composition.assets.filter((entry) => entry.kind === 'image').map((entry) => [entry.asset_id, fileUrl(entry.path)])),
      videoFrames: extractSources(composition, frames, folder), codeMotionRuntimes: {},
    });
    for (const [index, frame] of frames.entries()) fs.writeFileSync(path.join(folder, `page-${index + 1}.png`), await page.paint(frame));
  } finally {
    await page.close();
  }
  const pick = frames.map((frame) => `eq(n,${frame})`).join('+');
  ffmpeg(['-loglevel', 'error', '-i', video, '-framerate', String(FPS), '-i', path.join(folder, 'page-%d.png'), '-filter_complex',
    `[0:v]select='${pick}',settb=1/${FPS},setpts=N,split[film][copie];[copie]${EXACT_RGB}[images];[1:v]${TO_MASTER},settb=1/${FPS},setpts=N[page];[film][page]ssim=stats_file=ssim.txt[mesure]`,
    '-map', '[mesure]', '-f', 'null', '-', '-map', '[images]', '-fps_mode', 'passthrough', path.join(folder, 'film-%d.png')], { cwd: folder });
  const scores = [...fs.readFileSync(path.join(folder, 'ssim.txt'), 'utf8').matchAll(/All:([\d.]+)/g)].map((match) => Number(match[1]));
  assert.equal(scores.length, frames.length, 'chaque instant doit être mesuré');
  const zones = (pattern) => ffmpeg(['-loglevel', 'error', '-i', path.join(folder, pattern), '-vf', 'scale=32:18:flags=area,format=rgb24',
    '-fps_mode', 'passthrough', '-f', 'rawvideo', 'pipe:1']).stdout;
  const [film, reference] = [zones('film-%d.png'), zones('page-%d.png')];
  const size = 32 * 18 * 3;
  return scores.map((ssim, index) => {
    const values = film.subarray(index * size, (index + 1) * size);
    return { ssim, shift: values.reduce((worst, value, i) => Math.max(worst, Math.abs(value - reference[index * size + i])), 0) };
  });
}

function assertParity(t, label, scores, names, folder) {
  const report = scores.map(({ ssim, shift }, index) => `${ssim.toFixed(5)}  couleur ±${shift}  ${names[index]}`);
  const lowest = Math.min(...scores.map(({ ssim }) => ssim));
  const average = scores.reduce((sum, { ssim }) => sum + ssim, 0) / scores.length;
  t.diagnostic(`${label} : SSIM minimale ${lowest.toFixed(5)}, moyenne ${average.toFixed(5)}`);
  for (const line of report) t.diagnostic(line);
  if (lowest >= MIN_SSIM && scores.every(({ shift }) => shift <= MAX_COLOR_SHIFT)) return;
  // Le profil est effacé en fin de test : garder les images qui expliquent l'écart.
  const kept = process.env.TC_PARITY_KEEP;
  if (kept) fs.cpSync(folder, path.join(kept, path.basename(folder)), { recursive: true });
  assert.fail(`${label} : SSIM sous ${MIN_SSIM} ou couleur au-delà de ±${MAX_COLOR_SHIFT}\n${report.join('\n')}`);
}

// --- Gate --------------------------------------------------------------------------------------

test('l’export natif rend exactement ce que montre l’aperçu', { timeout: 1_200_000 }, async (t) => {
  const session = await startSession(t);
  try {
    const media = path.join(session.profile.root, 'medias');
    const assets = Object.entries(makeMedia(media)).map(([id, file]) => asset(id, file));
    const scene = await bakeLiveScene(session);
    const montage = writeComposition(session, mainMontage(newMontage(session, 'Parité'), assets, scene));
    const first = await exportMontage(session, montage);
    t.diagnostic(`premier export : ${(first.elapsedMs / 1000).toFixed(1)} s, ${JSON.stringify(first.native)}`);

    await t.test('trois classes de segments, dans l’ordre prévu', () => {
      const { classA, classB, classC, reused } = first.native.spans;
      assert.deepEqual([classA, classC, reused], [2, 2, 0]);
      assert.ok(classB >= 3, `${classB} segments B`);
    });

    await t.test('ffprobe : profil maître et nombre exact d’images', () => {
      const { streams } = ffprobe(first.file, '-count_frames');
      const video = streams.find((stream) => stream.codec_type === 'video');
      const audio = streams.find((stream) => stream.codec_type === 'audio');
      assert.deepEqual(
        [video.codec_name, video.pix_fmt, video.width, video.height, Number(video.nb_read_frames), video.avg_frame_rate],
        ['h264', 'yuv420p', WIDTH, HEIGHT, FRAMES, `${FPS}/1`],
      );
      assert.deepEqual([video.color_space, video.color_primaries, video.color_transfer, video.color_range], ['bt709', 'bt709', 'bt709', 'tv']);
      assert.deepEqual([audio.codec_name, audio.sample_rate, audio.channels], ['aac', '48000', 2]);
    });

    await t.test('décodage intégral sans erreur aux raccords', () => {
      ffmpeg(['-v', 'error', '-xerror', '-i', first.file, '-f', 'null', '-']);
    });

    await t.test('sonie maître à −14 LUFS', (sub) => {
      const { integrated, truePeak } = measureLoudness(first.file);
      sub.diagnostic(`${integrated} LUFS, ${truePeak} dBTP`);
      assert.ok(Math.abs(integrated + 14) <= 0.5, `sonie ${integrated} LUFS`);
      assert.ok(truePeak <= -1, `crête ${truePeak} dBTP`);
    });

    await t.test('dix instants identiques à l’aperçu', async (sub) => {
      const folder = path.join(session.profile.root, 'parite');
      const scores = await compare(montage, first.file, INSTANTS.map(([frame]) => frame), folder);
      assertParity(sub, 'montage A → B → C → A', scores, INSTANTS.map(([frame, name]) => `image ${frame}, ${name}`), folder);
    });

    await t.test('retoucher un texte ne recalcule que son segment', async (sub) => {
      const edited = structuredClone(montage);
      edited.text_clips[0].text = 'QUATRE MOTS UN PEU CHANGÉS';
      const again = await exportMontage(session, writeComposition(session, edited));
      const { classA, classB, classC, reused } = again.native.spans;
      sub.diagnostic(`second export : ${(again.elapsedMs / 1000).toFixed(1)} s au lieu de ${(first.elapsedMs / 1000).toFixed(1)} s`);
      assert.equal(classA + classB + classC - reused, 1, 'un seul segment recalculé');
      assert.ok(again.elapsedMs < first.elapsedMs * 0.6, `${again.elapsedMs} ms après ${first.elapsedMs} ms`);
      const { streams } = ffprobe(again.file, '-count_frames');
      assert.equal(Number(streams.find((stream) => stream.codec_type === 'video').nb_read_frames), FRAMES);
    });

    await t.test('caméra 2.5D et lumière identiques à l’aperçu', async (sub) => {
      const lit = writeComposition(session, litMontage(newMontage(session, 'Lumière'), assets));
      const made = await exportMontage(session, lit);
      assert.deepEqual([made.native.spans.classA, made.native.spans.classB], [0, 0]);
      const frames = [10, 45];
      const folder = path.join(session.profile.root, 'parite-lumiere');
      assertParity(sub, 'caméra et lumière', await compare(lit, made.file, frames, folder), frames.map((frame) => `image ${frame}`), folder);
    });
  } finally {
    await session.close();
  }
});
