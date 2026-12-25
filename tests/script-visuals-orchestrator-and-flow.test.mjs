import assert from 'node:assert/strict';
import test from 'node:test';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import {
  buildImportFromAcquisition,
  buildRoutingPlan,
  computePhashHammingDistance,
  executeRoutingPlan,
} from '../tools/script-visuals-orchestrator.mjs';
import { buildFlowJobFromRouting } from '../native/track-content-desktop/agent-control/flow-batch-plan.mjs';
import {
  collectFlowOutputs,
  detectImageFormatAndDimensions,
} from '../native/track-content-desktop/agent-control/flow-collect.mjs';

function minimalPng(width = 640, height = 360, fill = 0x11) {
  const header = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(25);
  ihdr.writeUInt32BE(13, 0);
  ihdr.write('IHDR', 4);
  ihdr.writeUInt32BE(width, 8);
  ihdr.writeUInt32BE(height, 12);
  ihdr[16] = 8;
  ihdr[17] = 6;
  const tail = Buffer.from([fill, 0xaa, 0xbb, 0xcc]);
  return Buffer.concat([header, ihdr, tail]);
}

test('script-visuals-orchestrator routes multi-medium beats and flags long static image beats', () => {
  const showDoc = {
    project_id: 'projet-16',
    document_id: 'doc-1',
    document_revision: 4,
    passages: [
      {
        passage_id: '11111111-1111-4111-8111-111111111111',
        act_id: 'acte-01',
        act_label: 'Prologue',
        start_us: 0,
        end_us: 4_000_000,
        text: 'Au bout de la route de la Combe d’Ire.',
        visual_role: 'archive_proof',
        target_medium: 'local_image',
        visual_brief: 'Photo actuelle du parking du Martinet',
      },
      {
        passage_id: '22222222-2222-4222-8222-222222222222',
        act_id: 'acte-01',
        act_label: 'Prologue',
        start_us: 4_000_000,
        end_us: 13_000_000,
        text: '25 douilles, 21 tirs estimés.',
        visual_role: 'schema_motion',
        target_medium: 'motion_graphic',
        visual_brief: 'Deux compteurs séparés 25 douilles vs 21 tirs',
      },
      {
        passage_id: '33333333-3333-4333-8333-333333333333',
        act_id: 'acte-01',
        act_label: 'Prologue',
        start_us: 13_000_000,
        end_us: 20_000_000,
        text: 'Un break BMW enfoncé dans le talus.',
        visual_role: 'flow_illustration',
        target_medium: 'flow_image',
        visual_brief: 'Illustration ambiance break sombre dans talus alpin brumeux',
      },
    ],
  };

  const plan = buildRoutingPlan(showDoc, { actId: 'acte-01', folderId: '00000016' });
  assert.equal(plan.summary.beat_count, 3);
  assert.equal(plan.summary.zero_static_image_policy, true);
  assert.equal(plan.beats[0].skill, 'search_wikimedia_archives');
  assert.equal(plan.beats[0].requires_motion_animation, true);
  assert.equal(plan.beats[1].skill, 'search_svg_vectors_icons');
  assert.match(plan.beats[1].warnings[0], /découper/i);
  assert.equal(plan.beats[2].skill, 'google_flow_images');
  assert.match(plan.beats[2].warnings[0], /6 s/);
});

test('script-visuals-orchestrator builds agent import JSON, caps images at 6s, and detects perceptual duplicates', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-orch-'));
  const mediaRoot = path.join(root, 'medias');
  const folderId = '00000016';
  const imgDir = path.join(mediaRoot, folderId, '01_sources', 'images');
  await mkdir(imgDir, { recursive: true });

  try {
    const fileA = path.join(imgDir, 'martinet.png');
    const fileB = path.join(imgDir, 'lac.png');
    await writeFile(fileA, minimalPng(640, 360, 0x11));
    await writeFile(fileB, minimalPng(640, 360, 0x22));

    const showDoc = {
      passages: [
        {
          passage_id: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
          start_us: 0,
          end_us: 10_000_000,
          text: 'Un long passage.',
        },
      ],
    };
    const acquisitionManifest = {
      assets: [
        {
          id: 'img-martinet',
          provider: 'wikimedia',
          kind: 'image',
          title: 'Parking du Martinet 2026',
          creator: 'Rémih',
          licenseName: 'CC BY-SA 4.0',
          sourceUrl: 'https://commons.wikimedia.org/wiki/File:Martinet.jpg',
          localPath: `medias/${folderId}/01_sources/images/martinet.png`,
          passageIds: ['aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa'],
        },
        {
          id: 'img-lac',
          provider: 'wikimedia',
          kind: 'image',
          title: 'Lac Annecy',
          creator: 'Florian',
          licenseName: 'CC BY-SA 4.0',
          sourceUrl: 'https://commons.wikimedia.org/wiki/File:Lac.jpg',
          localPath: `medias/${folderId}/01_sources/images/lac.png`,
          recommendationRole: 'alternative',
        },
      ],
    };

    const res = await buildImportFromAcquisition({
      acquisitionManifest,
      showDoc,
      folderId,
      projectId: 'projet-16',
      expectedRevision: 5,
      mediaRoot,
      phashMap: {
        [fileA]: 'ffffffff00000000',
        [fileB]: 'fffffffe00000000',
      },
    });

    assert.equal(res.import_request.candidates.length, 2);
    assert.equal(res.import_request.candidates[0].declared_use, 'own_or_licensed');
    assert.equal(res.import_request.candidates[0].perceptual_hash, 'ffffffff00000000');
    assert.equal(res.import_request.placements.length, 1);
    assert.equal(res.import_request.placements[0].end_us, 6_000_000);
    assert.ok(res.warnings.some((w) => w.includes('Quasi-doublon perceptuel')));
    assert.equal(computePhashHammingDistance('ffffffff00000000', 'fffffffe00000000'), 1);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('flow-batch-plan --from-routing and flow-collect generate receipt and verified hub import', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-flow-collect-'));
  const mediaRoot = path.join(root, 'medias');
  const projectRoot = path.join(root, 'project');
  const downloads = path.join(root, 'downloads');
  await mkdir(downloads, { recursive: true });

  try {
    const routing = {
      project_id: 'projet-16',
      act_id: 'acte-01',
      beats: [
        {
          passage_id: '44444444-4444-4444-8444-444444444444',
          start_us: 13_000_000,
          end_us: 18_000_000,
          skill: 'google_flow_images',
          visual_role: 'flow_illustration',
          target_medium: 'flow_image',
          visual_brief: 'Dark red estate car stuck in alpine forest bank, misty, 16:9',
          text: 'BMW dans le talus',
        },
      ],
    };
    const job = buildFlowJobFromRouting(routing, {
      jobId: 'chevaline-acte1',
      flowProjectUrl: 'https://labs.google/fx/tools/flow/project/abc123',
      aspectRatio: '16:9',
      globalDirection: 'Cold forensic documentary photography, desaturated alpine tones.',
    });
    assert.equal(job.count, 1);
    assert.equal(job.beat_mappings.length, 1);

    const dlImg = path.join(downloads, 'flow_result_1.png');
    const pngBytes = minimalPng(1280, 720, 0x55);
    await writeFile(dlImg, pngBytes);
    assert.deepEqual(detectImageFormatAndDimensions(pngBytes), {
      ext: '.png',
      mime: 'image/png',
      width: 1280,
      height: 720,
    });

    const collected = await collectFlowOutputs({
      job,
      folderId: '00000016',
      files: [dlImg],
      expectedRevision: 7,
      mediaRoot,
      projectRoot,
    });

    assert.equal(collected.receipt.collected_count, 1);
    const expectedSha = createHash('sha256').update(pngBytes).digest('hex');
    assert.equal(collected.receipt.items[0].sha256, expectedSha);
    assert.ok(collected.receipt.items[0].media_path.includes(path.join('02_generations', 'flow_images')));
    assert.equal(collected.importRequest.candidates[0].ai_generated, true);
    assert.equal(collected.importRequest.candidates[0].source_skill, 'google_flow_images');
    assert.equal(collected.importRequest.placements[0].start_us, 13_000_000);
    assert.equal(collected.importRequest.placements[0].end_us, 18_000_000);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test('script-visuals-orchestrator executeRoutingPlan resolves keyless beats, deduplicates across beats, downloads with SHA-256, and isolates CEF beats', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'track-exec-route-'));
  const mediaRoot = path.join(root, 'medias');
  const pngA = minimalPng(800, 450, 0x33);
  const pngB = minimalPng(800, 450, 0x44);

  try {
    const showDoc = {
      passages: [
        {
          passage_id: '11111111-1111-4111-8111-111111111111',
          act_id: 'acte-01',
          start_us: 0,
          end_us: 4_000_000,
          text: 'Parking du Martinet',
          visual_role: 'archive_proof',
          target_medium: 'local_image',
          visual_brief: 'Parking montagne foret',
        },
        {
          passage_id: '22222222-2222-4222-8222-222222222222',
          act_id: 'acte-01',
          start_us: 4_000_000,
          end_us: 8_000_000,
          text: 'Route alpine',
          visual_role: 'archive_proof',
          target_medium: 'local_image',
          visual_brief: 'Route forestiere etroite',
        },
        {
          passage_id: '33333333-3333-4333-8333-333333333333',
          act_id: 'acte-01',
          start_us: 8_000_000,
          end_us: 12_000_000,
          text: 'Illustration ambiance',
          visual_role: 'flow_illustration',
          target_medium: 'flow_image',
          visual_brief: 'Break sombre talus brumeux',
        },
      ],
    };

    const sharedItems = [
      {
        id: 'wm-1',
        provider: 'wikimedia',
        kind: 'image',
        title: 'Martinet',
        creator: 'Auteur A',
        sourceUrl: 'https://commons.wikimedia.org/wiki/File:A.png',
        downloadUrl: 'https://upload.example.test/a.png',
        mime: 'image/png',
      },
      {
        id: 'wm-2',
        provider: 'wikimedia',
        kind: 'image',
        title: 'Route',
        creator: 'Auteur B',
        sourceUrl: 'https://commons.wikimedia.org/wiki/File:B.png',
        downloadUrl: 'https://upload.example.test/b.png',
        mime: 'image/png',
      },
    ];

    const execution = await executeRoutingPlan(showDoc, {
      actId: 'acte-01',
      folderId: '00000016',
      download: true,
      mediaRoot,
      searchFn: async () => ({ provider: 'wikimedia', kind: 'image', count: 2, items: sharedItems }),
      fetchFn: async (url) => {
        const buf = url.endsWith('a.png') ? pngA : pngB;
        return new Response(buf, { status: 200, headers: { 'Content-Type': 'image/png' } });
      },
    });

    assert.equal(execution.summary.total_beats, 3);
    assert.equal(execution.summary.resolved_keyless_beats, 2);
    assert.equal(execution.summary.downloaded_assets, 2);
    assert.equal(execution.summary.pending_cef_or_studio_count, 1);
    assert.equal(execution.summary.failed_queries, 0);
    assert.equal(execution.resolved_beats[0].selected_asset_id, 'wm-1');
    assert.equal(execution.resolved_beats[1].selected_asset_id, 'wm-2');
    assert.equal(execution.acquisition_manifest.assets[0].sha256, createHash('sha256').update(pngA).digest('hex'));
    assert.equal(execution.acquisition_manifest.assets[1].sha256, createHash('sha256').update(pngB).digest('hex'));
    assert.equal(execution.pending_cef_or_studio_beats[0].skill, 'google_flow_images');
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
