import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, rm } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { readReviewManifest } from './studio-review-publish.mjs';

async function fixture(run) {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-content-studio-review-'));
  try {
    const production = path.join(root, 'project/00000001/production');
    await mkdir(production, { recursive: true });
    await writeFile(path.join(root, 'project/00000001/Info.md'), '- Identifiant Studio (`projectId`) : `project-fixture`\n');
    await writeFile(path.join(production, 'frame.png'), 'parser fixture');
    await writeFile(path.join(production, 'video.mp4'), 'parser fixture');
    const manifest = {
      format: 'track-content-studio-review-v1', schemaVersion: 1, projectId: 'project-fixture', agentId: 'test-agent',
      scenes: [{ order: 1, title: 'Scene', path: 'production/frame.png', intent: 'Intent', visualRationale: 'Visual rationale', motionPlan: 'Motion plan' }],
      videos: [{ name: 'Video', path: 'production/video.mp4' }],
    };
    const read = async () => {
      await writeFile(path.join(production, 'review.json'), JSON.stringify(manifest));
      return readReviewManifest('project/00000001/production/review.json', 'project-fixture', { repositoryRoot: root });
    };
    await run({ root, production, manifest, read });
  } finally {
    const resolved = path.resolve(root);
    if (path.dirname(resolved) !== path.resolve(os.tmpdir()) || !path.basename(resolved).startsWith('track-content-studio-review-')) throw new Error('Fixture cleanup target is not confined.');
    await rm(resolved, { recursive: true, force: true });
  }
}

test('accepts project-confined frames and videos with exact hashes', async () => fixture(async ({ read }) => {
  const result = await read();
  assert.equal(result.scenes.length, 1);
  assert.equal(result.videos.length, 1);
  assert.match(result.scenes[0].sha256, /^[a-f0-9]{64}$/u);
}));
test('rejects a different project before publication', async () => fixture(async ({ manifest, read }) => {
  manifest.projectId = 'another-project';
  await assert.rejects(read(), /projectId exact/u);
}));
test('rejects a media path outside the canonical project', async () => fixture(async ({ root, manifest, read }) => {
  await writeFile(path.join(root, 'outside.png'), 'outside');
  manifest.scenes[0].path = '../../outside.png';
  await assert.rejects(read(), /dossier canonique/u);
}));
test('rejects a changed source with a frozen expected hash', async () => fixture(async ({ manifest, read }) => {
  manifest.scenes[0].sha256 = '0'.repeat(64);
  await assert.rejects(read(), /média a changé/u);
}));
test('binds request idempotence to media contents, not only the JSON path', async () => fixture(async ({ production, read }) => {
  const first = await read();
  await writeFile(path.join(production, 'frame.png'), 'updated fixture');
  const next = await read();
  assert.equal(first.sha256, next.sha256);
  assert.notEqual(first.fingerprint, next.fingerprint);
}));
test('rejects unordered scenes and unsupported review media', async () => fixture(async ({ manifest, production, read }) => {
  manifest.scenes[0].order = 2;
  await assert.rejects(read(), /ordre 1 à N/u);
  manifest.scenes[0].order = 1;
  await writeFile(path.join(production, 'frame.txt'), 'fixture');
  manifest.scenes[0].path = 'production/frame.txt';
  await assert.rejects(read(), /Type de média/u);
}));
