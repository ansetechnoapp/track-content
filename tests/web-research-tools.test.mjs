import assert from 'node:assert/strict';
import test from 'node:test';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { mkdtemp, rm } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { prepareSvgSource, validateSvgSafety } from '../tools/svg-asset-prepare.mjs';
import { inferMediaExtension, validateAsset } from '../tools/media-research-core.mjs';
import { toManifestAsset } from '../tools/media-archive-search.mjs';
import {
  directSourceRefusal,
  isSemanticallyRelevant,
  isStrictCcBy,
  normalizeScenesInput,
  resolveDirectLicense,
} from '../tools/scene-media-runner.mjs';

const execFileAsync = promisify(execFile);

test('svg-asset-prepare allows standard W3C XML namespaces and blocks remote URLs', () => {
  const safeSvg = '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 24 24"><path id="icon" d="M2 2h20v20H2z"/></svg>';
  const prepared = prepareSvgSource(safeSvg);
  assert.equal(prepared.viewBox, '0 0 24 24');
  assert.ok(prepared.byteLength > 0);
  assert.equal(prepared.layers.length, 1);

  assert.throws(
    () => validateSvgSafety('<svg xmlns="http://www.w3.org/2000/svg"><image href="https://evil.example/a.png"/></svg>'),
    /élément ou lien interdit/,
  );
  assert.throws(
    () => validateSvgSafety('<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>'),
    /élément ou lien interdit/,
  );
  assert.throws(
    () => validateSvgSafety('<svg xmlns="http://www.w3.org/2000/svg"><g onclick="x()"/></svg>'),
    /gestionnaire d'événement/,
  );
});

test('media-research-core validates newly integrated zero-key archive providers', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-archive-hosts-'));
  try {
    const base = {
      title: 'Archive sample',
      creator: 'NASA',
      licenseName: 'Public Domain',
      licenseCheckedAt: '2026-11-28',
      urlObservedAt: '2026-11-28',
      usage: 'production_candidate',
    };
    assert.ok(
      validateAsset(
        {
          ...base,
          id: 'nasa-apollo',
          provider: 'nasa',
          kind: 'image',
          sourceUrl: 'https://images.nasa.gov/details/as11-40-5874',
          downloadUrl: 'https://images-assets.nasa.gov/image/as11-40-5874/as11-40-5874~orig.jpg',
          licenseUrl: 'https://www.nasa.gov/nasa-brand-center/images-and-media/',
          localPath: 'media/nasa-apollo.jpg',
        },
        root,
      ),
    );
    assert.ok(
      validateAsset(
        {
          ...base,
          id: 'ia-health',
          provider: 'internet-archive',
          kind: 'video',
          sourceUrl: 'https://archive.org/details/HealthYo1953',
          downloadUrl: 'https://ia800304.us.archive.org/12/items/HealthYo1953/HealthYo1953.mp4',
          licenseUrl: 'https://creativecommons.org/publicdomain/mark/1.0/',
          localPath: 'media/ia-health.mp4',
        },
        root,
      ),
    );
    assert.throws(
      () =>
        validateAsset(
          {
            ...base,
            id: 'bad-host',
            provider: 'met-museum',
            kind: 'image',
            sourceUrl: 'https://www.metmuseum.org/art/collection/search/203938',
            downloadUrl: 'https://untrusted.example/img.jpg',
            licenseUrl: 'https://creativecommons.org/publicdomain/zero/1.0/',
            localPath: 'media/met.jpg',
          },
          root,
        ),
      /non documenté/i,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('media-archive-search CLI prints help cleanly', async () => {
  const { stdout } = await execFileAsync(process.execPath, ['tools/media-archive-search.mjs', '--help'], {
    windowsHide: true,
  });
  assert.match(stdout, /wikimedia\|internet-archive\|nasa\|met-museum\|art-institute-chicago\|iconify\|wikipedia/);
});

test('inferMediaExtension and toManifestAsset preserve real PNG, WebM, and LOC URLs', async () => {
  assert.equal(inferMediaExtension({ kind: 'image', mime: 'image/png', downloadUrl: 'https://upload.wikimedia.org/a/b/Wafer.png' }), '.png');
  assert.equal(inferMediaExtension({ kind: 'video', mime: 'video/webm', downloadUrl: 'https://upload.wikimedia.org/a/b/Clip.webm' }), '.webm');
  const pngAsset = toManifestAsset({
    id: 'wikimedia-202131836',
    title: 'Wafer.png',
    creator: 'Author',
    sourceUrl: 'https://commons.wikimedia.org/wiki/File:Wafer.png',
    downloadUrl: 'https://upload.wikimedia.org/wikipedia/commons/b/bf/Wafer.png',
    licenseName: 'CC BY 4.0',
    licenseUrl: 'https://creativecommons.org/licenses/by/4.0/',
    licenseCheckedAt: '2026-12-22',
    urlObservedAt: '2026-12-22',
    kind: 'image',
    provider: 'wikimedia',
    mime: 'image/png',
  });
  assert.equal(pngAsset.localPath, 'assets/wikimedia-202131836.png');

  const root = await mkdtemp(path.join(os.tmpdir(), 'track-loc-host-'));
  try {
    assert.ok(
      validateAsset(
        {
          id: 'loc-wright',
          title: 'First flight',
          creator: 'Library of Congress',
          provider: 'loc',
          kind: 'image',
          usage: 'production_candidate',
          sourceUrl: 'https://www.loc.gov/item/2001696426/',
          downloadUrl: 'https://tile.loc.gov/storage-services/service/pnp/ppprs/00600/00626v.jpg',
          licenseName: 'Public Domain / No known restrictions (LOC)',
          licenseUrl: 'https://www.loc.gov/legal/',
          licenseCheckedAt: '2026-12-22',
          urlObservedAt: '2026-12-22',
          localPath: 'media/loc-wright.jpg',
        },
        root,
      ),
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('scene-media-runner normalizes routing plans and skips pure text/motion beats', () => {
  const scenes = normalizeScenesInput({
    opts: {},
    rawFilePayload: {
      format: 'track-content-visual-routing-v1',
      beats: [
        { index: 1, passage_id: 'p1', visual_role: 'broll_action', target_medium: 'video_clip', duration_us: 4_500_000, visual_brief: 'engineer in cleanroom' },
        { index: 2, passage_id: 'p2', visual_role: 'archive_proof', target_medium: 'local_image', duration_us: 5_000_000, visual_brief: 'ASML headquarters Veldhoven' },
        { index: 3, passage_id: 'p3', visual_role: 'a_roll', target_medium: 'video_clip', duration_us: 6_000_000, visual_brief: 'apollo mission launch control speech' },
        { index: 4, passage_id: 'p4', visual_role: 'kinetic_typography', target_medium: 'text_graphic', duration_us: 3_000_000, visual_brief: '380M$' },
      ],
    },
  });
  assert.equal(scenes.length, 3);
  assert.deepEqual(
    scenes.map((s) => ({ id: s.sceneId, role: s.role, prefer: s.prefer })),
    [
      { id: 'S001', role: 'b_roll', prefer: 'video' },
      { id: 'S002', role: 'b_roll', prefer: 'image' },
      { id: 'S003', role: 'a_roll', prefer: 'video' },
    ],
  );
});

test('scene-media-runner refuses external URLs without a verified licence', async () => {
  const url = 'https://example.org/clip.mp4';
  assert.match(directSourceRefusal({ sourceUrl: url }), /Licence non vérifiée/u);
  assert.match(directSourceRefusal({ sourceUrl: url, licenseName: 'CC BY 4.0' }), /Licence non vérifiée/u);
  assert.match(directSourceRefusal({ sourceUrl: 'file:///c:/clip.mp4', useYtdlp: true }), /HTTPS/u);
  assert.equal(resolveDirectLicense({ sourceUrl: url }, {}), null);
  const declared = { sourceUrl: url, licenseName: 'CC BY 4.0', licenseUrl: 'https://creativecommons.org/licenses/by/4.0/' };
  assert.equal(directSourceRefusal(declared), null);
  assert.equal(resolveDirectLicense(declared, {}).licenseBasis, 'declared');
  const youtube = 'Creative Commons Attribution license (reuse allowed)';
  assert.equal(resolveDirectLicense({}, { detected_license: youtube }).licenseBasis, 'detected');
  assert.equal(resolveDirectLicense(declared, { detected_license: 'CC BY-NC 4.0' }), null);

  const samples = [youtube, 'CC BY 4.0', 'CC BY-NC 4.0', 'CC-BY-ND', 'CC BY-SA 3.0', 'Creative Commons', 'Standard YouTube License', ''];
  const expected = [true, true, false, false, false, false, false, false];
  assert.deepEqual(samples.map(isStrictCcBy), expected);
  const { stdout } = await execFileAsync(
    'python',
    ['-c', 'import json,sys; sys.path.insert(0,"tools"); from scene_media_processor import is_strict_cc_by; print(json.dumps([is_strict_cc_by(s) for s in json.loads(sys.argv[1])]))', JSON.stringify(samples)],
    { env: { ...process.env, PYTHONDONTWRITEBYTECODE: '1' } },
  );
  assert.deepEqual(JSON.parse(stdout), expected);
});

test('scene-media-runner reads a Visual Director shot list and keeps only filmed or archive shots', () => {
  const shot = (sceneId, generationMethod, endUs, extra = {}) => ({ sceneId, generationMethod, startUs: 0, endUs, ...extra });
  const scenes = normalizeScenesInput({
    opts: {},
    rawFilePayload: {
      schemaVersion: 1,
      scenes: [
        shot('S001', 'template_svg_html', 5_000_000),
        shot('S002', 'video_broll', 900_000, { narrationExcerpt: 'trois pages officielles' }),
        shot('S003', 'reuse_archive', 30_000_000, { visualPromptOrQuery: 'apollo control room', narrationExcerpt: 'ignoré' }),
        shot('S004', 'stage_25d', 5_000_000),
        shot('S005', 'ai_generative', 5_000_000),
      ],
    },
  });
  assert.deepEqual(
    scenes.map((s) => [s.sceneId, s.durationSec, s.query]),
    [['S002', 2, 'trois pages officielles'], ['S003', 12, 'apollo control room']],
  );
});

test('generic stock matching needs two hits, or one explicit proper noun', () => {
  const stock = (title) => ({ provider: 'pixabay', title });
  assert.equal(isSemanticallyRelevant(stock('office desk'), 'engineer office laptop'), false);
  assert.equal(isSemanticallyRelevant(stock('office laptop'), 'engineer office laptop'), true);
  assert.equal(isSemanticallyRelevant(stock('Zapier screen'), 'pricing page Zapier'), true);
  assert.equal(isSemanticallyRelevant({ provider: 'wikimedia', title: 'office desk' }, 'engineer office laptop'), true);
});
