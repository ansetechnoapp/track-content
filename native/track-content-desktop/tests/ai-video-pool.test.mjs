import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { buildFlowVideoPlan, isFlowPeakPauseWat } from '../agent-control/flow-video-plan.mjs';
import { collectAiVideoOutputs, detectVideoFormatFromHeader } from '../agent-control/ai-video-collect.mjs';

test('buildFlowVideoPlan enforces max 5 clips, Veo 3.1 Lite 8s, and WAT peak warning', () => {
  const peakDate = new Date('2026-12-26T15:30:00Z'); // 16h30 WAT
  assert.equal(isFlowPeakPauseWat(peakDate), true);
  const plan = buildFlowVideoPlan(
    {
      schema_version: 1,
      job_id: 'ep01-hero',
      desktop_project_id: 'proj_1',
      flow_project_url: 'https://labs.google/fx/tools/flow/project/abc123',
      aspect_ratio: '16:9',
      clips: [
        { id: 'HERO-01', role: 'a_roll_hero', mode: 'first_frame_i2v', prompt: 'Slow push-in over server racks.' },
      ],
    },
    peakDate,
  );
  assert.equal(plan.estimated_credits, 10);
  assert.equal(plan.clips[0].number_of_outputs, 1);
  assert.equal(plan.clips[0].mute_ai_audio_on_import, true);
  assert.ok(plan.peak_pause_wat_warning);

  assert.throws(() =>
    buildFlowVideoPlan({
      schema_version: 1,
      job_id: 'too-big',
      desktop_project_id: 'proj_1',
      flow_project_url: 'https://labs.google/fx/tools/flow/project/abc123',
      clips: Array.from({ length: 6 }, (_, i) => ({ id: `V${i}`, prompt: 'Move' })),
    }),
  );
});

test('collectAiVideoOutputs validates MP4 header, writes into 02_generations/ai_videos and seals receipt', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'tc-ai-vid-'));
  try {
    const fakeMp4 = Buffer.concat([Buffer.from([0, 0, 0, 24]), Buffer.from('ftypisom0000')]);
    assert.equal(detectVideoFormatFromHeader(fakeMp4).ext, '.mp4');
    const src = path.join(root, 'clip.mp4');
    await writeFile(src, fakeMp4);

    const res = await collectAiVideoOutputs({
      jobId: 'hero-batch',
      folderId: '00000042',
      providerId: 'google_flow',
      modelId: 'veo-3.1-lite',
      files: [src],
      mediaRoot: path.join(root, 'medias'),
      projectRoot: path.join(root, 'project'),
    });
    assert.equal(res.collected_count, 1);
    assert.match(res.collected[0].destPath.replace(/\\/gu, '/'), /02_generations\/ai_videos\/hero-batch-1_[a-f0-9]{8}\.mp4$/u);
    assert.equal(res.collected[0].provenance.commercialStatus, 'verified_commercial');
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
