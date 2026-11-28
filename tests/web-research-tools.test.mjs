import assert from 'node:assert/strict';
import test from 'node:test';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { mkdtemp, rm } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { prepareSvgSource, validateSvgSafety } from '../tools/svg-asset-prepare.mjs';
import { validateAsset } from '../tools/media-research-core.mjs';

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
