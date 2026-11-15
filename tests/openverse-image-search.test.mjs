import assert from 'node:assert/strict';
import test from 'node:test';
import { mkdir, mkdtemp, rm, symlink, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { buildSearchUrl, toOpenverseAsset } from '../tools/openverse-image-search.mjs';
import { normalizeMediaHubAsset, resolveMediaHubAssetPath, validateAsset, verifyMediaHubAssetPath } from '../tools/media-research-core.mjs';

const id = '1e49f93c-3bd9-499c-8340-9f19c7b54fd0';
const sample = () => ({
  id,
  title: 'Blue Ocean Waves',
  creator: 'Image Catalog',
  creator_url: 'https://www.flickr.com/photos/132795455@N08',
  foreign_landing_url: 'https://www.flickr.com/photos/132795455@N08/20545162514',
  detail_url: `https://api.openverse.org/v1/images/${id}/`,
  url: 'https://live.staticflickr.com/5645/20545162514_d44183d1bd_b.jpg',
  filetype: null,
  license: 'cc0',
  license_version: '1.0',
  license_url: 'https://creativecommons.org/publicdomain/zero/1.0/',
  attribution: 'Blue Ocean Waves by Image Catalog — CC0 1.0',
  provider: 'flickr',
  width: 1024,
  height: 683,
});

test('Openverse search is anonymous-friendly, capped, and defaults to reusable licenses', () => {
  const url = buildSearchUrl('blue ocean waves');
  assert.equal(url.origin, 'https://api.openverse.org');
  assert.equal(url.searchParams.get('license'), 'cc0,pdm');
  assert.equal(url.searchParams.get('mature'), 'false');
  assert.equal(url.searchParams.get('filter_dead'), 'true');
  assert.equal(url.searchParams.get('page_size'), '8');
  assert.throws(() => buildSearchUrl('ocean', 'by-nc', 8), /Licences admises/);
  assert.throws(() => buildSearchUrl('ocean', 'cc0', 21), /entier de 1 à 20/);
});

test('Openverse result keeps its page, creator, license and safe proxy download path', () => {
  const asset = toOpenverseAsset(sample(), { checkedAt: '2026-10-13' });
  assert.equal(asset.provider, 'openverse');
  assert.equal(asset.kind, 'image');
  assert.equal(asset.licenseName, 'CC0 1.0');
  assert.equal(asset.licenseCheckedAt, '2026-10-13');
  assert.equal(asset.sourceUrl, sample().foreign_landing_url);
  assert.equal(asset.downloadUrl, `https://api.openverse.org/v1/images/${id}/thumb/?full_size=true`);
  assert.equal(asset.attribution, sample().attribution);
  assert.equal(asset.licenseMetadataObservedAt, '2026-10-13');
  assert.match(asset.licenseVerificationBasis, /vérifier la page source/);
});

test('acquisition accepts only the full-size Openverse image proxy and compatible licenses', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-openverse-'));
  try {
    const asset = toOpenverseAsset(sample(), { checkedAt: '2026-10-13' });
    assert.equal(validateAsset(asset, root), path.resolve(root, asset.localPath));
    assert.throws(() => validateAsset({ ...asset, downloadUrl: 'https://api.openverse.org/v1/images/anything/' }, root), /proxy image pleine taille/);
    assert.throws(() => validateAsset({ ...asset, downloadUrl: asset.downloadUrl + '&api_key=secret' }, root), /proxy image pleine taille/);
    assert.throws(() => validateAsset({ ...asset, kind: 'video' }, root), /pas des B-rolls vidéo/);
    assert.throws(() => validateAsset({ ...asset, licenseCode: 'by-nc' }, root), /Licence Openverse non autorisée/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('media-research manifests can resolve local sources from the shared media hub only', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-openverse-hub-'));
  try {
    const mediaRoot = path.join(root, 'medias');
    const asset = {
      ...toOpenverseAsset(sample(), { checkedAt: '2026-10-13' }),
      mediaStorage: 'media-hub',
      localPath: '00000016/01_sources/images/GLOBAL_IMG_openverse-lake_raw.jpg',
    };
    assert.equal(validateAsset(asset, root, { mediaRoot }), path.join(mediaRoot, asset.localPath));
    assert.throws(() => validateAsset({ ...asset, localPath: '../outside.jpg' }, root, { mediaRoot }), /hors du hub/);
    assert.throws(() => validateAsset({ ...asset, localPath: path.join(mediaRoot, '00000016', 'image.jpg') }, root, { mediaRoot }), /chemin relatif/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('media-research reuses migrated hub paths and rejects cross-category references', () => {
  const root = path.resolve(os.tmpdir(), 'track-media-hub-review');
  const mediaRoot = path.join(root, 'medias');
  const base = {
    id: 'pixabay-vallee-305242',
    title: 'Vallée alpine',
    creator: 'tham_ms',
    sourceUrl: 'https://pixabay.com/videos/id-305242/',
    downloadUrl: 'https://cdn.pixabay.com/video/2025/09/20/305242_large.mp4',
    licenseName: 'Pixabay Content License',
    licenseUrl: 'https://pixabay.com/service/license-summary/',
    licenseCheckedAt: '2026-10-13',
    urlObservedAt: '2026-10-13',
    kind: 'video',
    provider: 'pixabay',
    usage: 'production_candidate',
    mediaStorage: 'media-hub',
    localPath: 'medias/00000016/01_sources/b-roll/SC01_BROLL_pixabay-vallee-305242_raw.mp4',
  };
  const normalized = normalizeMediaHubAsset(base, '00000016');
  assert.equal(normalized.localPath, '00000016/01_sources/b-roll/SC01_BROLL_pixabay-vallee-305242_raw.mp4');
  assert.equal(
    resolveMediaHubAssetPath(normalized, '00000016', root, mediaRoot),
    path.join(mediaRoot, '00000016', '01_sources', 'b-roll', 'SC01_BROLL_pixabay-vallee-305242_raw.mp4'),
  );
  assert.throws(
    () => resolveMediaHubAssetPath({ ...normalized, localPath: '00000016/01_sources/images/image.jpg' }, '00000016', root, mediaRoot),
    /catégorie B-roll ou image/u,
  );
  assert.throws(
    () => normalizeMediaHubAsset({ ...base, localPath: 'medias/00000017/01_sources/b-roll/other.mp4' }, '00000016'),
    /dossier du projet indiqué/u,
  );
});

test('media-research rejects a hub symlink that crosses the expected category', async (t) => {
  if (process.platform === 'win32') {
    t.skip('File symlink creation requires elevated Windows permissions on this host.');
    return;
  }
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-media-hub-symlink-'));
  try {
    const mediaRoot = path.join(root, 'medias');
    const projectRoot = path.join(mediaRoot, '00000016');
    const broll = path.join(projectRoot, '01_sources', 'b-roll');
    const images = path.join(projectRoot, '01_sources', 'images');
    await mkdir(broll, { recursive: true });
    await mkdir(images, { recursive: true });
    const image = path.join(images, 'GLOBAL_IMG_photo_raw.jpg');
    const linkedVideo = path.join(broll, 'SC01_BROLL_photo_raw.mp4');
    await writeFile(image, 'image fixture');
    await symlink(image, linkedVideo);
    await assert.rejects(
      verifyMediaHubAssetPath(linkedVideo, '00000016', mediaRoot, { kind: 'video' }),
      /catégorie B-roll ou image/u,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('Coverr public page assets accept only observed MP4 CDN paths', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-coverr-'));
  const asset = {
    id: 'coverr-ocean-waves-3953', provider: 'coverr', kind: 'video', usage: 'production_candidate',
    title: 'Ocean waves', creator: 'Non indiqué sur la page Coverr',
    sourceUrl: 'https://coverr.co/videos/ocean-waves-jolwnczjml',
    downloadUrl: 'https://cdn.coverr.co/videos/coverr-ocean-waves-3953/720p.mp4',
    licenseName: 'Coverr public site license', licenseUrl: 'https://coverr.co/license',
    licenseCheckedAt: '2026-10-13', urlObservedAt: '2026-10-13',
    localPath: 'media/coverr-ocean-waves-3953.mp4',
  };
  try {
    assert.equal(validateAsset(asset, root), path.resolve(root, asset.localPath));
    assert.throws(() => validateAsset({ ...asset, downloadUrl: 'https://cdn.coverr.co/unrelated/file.mp4' }, root), /MP4 publics observés/);
    assert.throws(() => validateAsset({ ...asset, downloadUrl: 'https://cdn.coverr.co/videos/coverr-ocean-waves-3953/720p.mp4?token=secret' }, root), /URL avec secret refusée/);
    assert.throws(() => validateAsset({ ...asset, kind: 'image' }, root), /MP4 publics observés/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
