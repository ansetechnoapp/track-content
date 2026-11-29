import { createHash, randomUUID } from 'node:crypto';
import { mkdir, readFile, rename, stat, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { getMediaRoot, getProjectMediaDir } from '../../../tools/media-path-resolver.mjs';
import { resolvePrimaryWorktreeRoot } from '../../../tools/worktree-runtime.mjs';

const FLOW_IMAGE_EXTENSIONS = new Set(['.png', '.jpg', '.jpeg', '.webp']);

export function detectImageFormatAndDimensions(buffer) {
  if (!Buffer.isBuffer(buffer) || buffer.length < 24) {
    throw new Error('Fichier image trop court ou illisible.');
  }
  // PNG
  if (
    buffer[0] === 0x89 &&
    buffer[1] === 0x50 &&
    buffer[2] === 0x4e &&
    buffer[3] === 0x47
  ) {
    return {
      ext: '.png',
      mime: 'image/png',
      width: buffer.readUInt32BE(16),
      height: buffer.readUInt32BE(20),
    };
  }
  // JPEG
  if (buffer[0] === 0xff && buffer[1] === 0xd8) {
    let offset = 2;
    while (offset + 9 < buffer.length) {
      if (buffer[offset] !== 0xff) break;
      const marker = buffer[offset + 1];
      const len = buffer.readUInt16BE(offset + 2);
      if (marker >= 0xc0 && marker <= 0xc3) {
        return {
          ext: '.jpg',
          mime: 'image/jpeg',
          height: buffer.readUInt16BE(offset + 5),
          width: buffer.readUInt16BE(offset + 7),
        };
      }
      offset += 2 + len;
    }
    return { ext: '.jpg', mime: 'image/jpeg', width: 0, height: 0 };
  }
  // WEBP (RIFF....WEBP)
  if (
    buffer.subarray(0, 4).toString('ascii') === 'RIFF' &&
    buffer.subarray(8, 12).toString('ascii') === 'WEBP'
  ) {
    const chunk = buffer.subarray(12, 16).toString('ascii');
    if (chunk === 'VP8X' && buffer.length >= 30) {
      const width = 1 + (buffer[24] | (buffer[25] << 8) | (buffer[26] << 16));
      const height = 1 + (buffer[27] | (buffer[28] << 8) | (buffer[29] << 16));
      return { ext: '.webp', mime: 'image/webp', width, height };
    }
    return { ext: '.webp', mime: 'image/webp', width: 0, height: 0 };
  }
  throw new Error('Format image non pris en charge (PNG, JPEG ou WebP attendu).');
}

function safeSlug(value) {
  return String(value || '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/gu, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/gu, '-')
    .replace(/^-+|-+$/gu, '')
    .slice(0, 64) || 'flow-img';
}

export async function collectFlowOutputs({
  job,
  folderId,
  files,
  expectedRevision = 1,
  mediaRoot = getMediaRoot(),
  projectRoot = null,
  phashMap = {},
  requestId = randomUUID(),
  repoRoot = process.cwd(),
}) {
  if (!job || typeof job !== 'object') {
    throw new Error('Journal/plan de lot Flow requis.');
  }
  if (!/^\d{8,}$/u.test(String(folderId || ''))) {
    throw new Error('--folder-id numérique (>= 8 chiffres) requis.');
  }
  if (!Array.isArray(files) || files.length === 0) {
    throw new Error('Au moins un fichier image téléchargé depuis Google Flow est requis.');
  }
  const resolvedProjectRoot = projectRoot
    ? path.resolve(projectRoot)
    : path.join(resolvePrimaryWorktreeRoot(repoRoot), 'project');
  const flowImagesDir = path.join(path.resolve(mediaRoot), folderId, '02_generations', 'flow_images');
  await mkdir(flowImagesDir, { recursive: true });
  const receiptsDir = path.join(resolvedProjectRoot, folderId, 'production', 'flow-jobs');
  await mkdir(receiptsDir, { recursive: true });

  const expectedIds = Array.isArray(job.expected_ids) ? job.expected_ids : [];
  const mappings = Array.isArray(job.beat_mappings) ? job.beat_mappings : [];
  const collected = [];
  const candidates = [];
  const placements = [];

  for (let index = 0; index < files.length; index += 1) {
    const srcPath = path.resolve(files[index]);
    const info = await stat(srcPath);
    if (!info.isFile() || info.size === 0) {
      throw new Error(`Fichier Flow vide ou absent : ${srcPath}`);
    }
    const extHint = path.extname(srcPath).toLowerCase();
    if (extHint && !FLOW_IMAGE_EXTENSIONS.has(extHint)) {
      throw new Error(`Extension non autorisée pour une sortie Flow : ${srcPath}`);
    }
    const bytes = await readFile(srcPath);
    const meta = detectImageFormatAndDimensions(bytes);
    const sha256 = createHash('sha256').update(bytes).digest('hex');
    const itemId = expectedIds[index] || `FLOW-${String(index + 1).padStart(2, '0')}`;
    const destName = `${safeSlug(job.job_id)}_${safeSlug(itemId)}_${sha256.slice(0, 8)}${meta.ext}`;
    const destPath = path.join(flowImagesDir, destName);
    const tmpPath = `${destPath}.${process.pid}.${randomUUID()}.tmp`;
    await writeFile(tmpPath, bytes, { flag: 'wx' });
    try {
      await rename(tmpPath, destPath);
    } catch {
      await mkdir(path.dirname(destPath), { recursive: true });
      await writeFile(destPath, bytes);
    }

    const mapping = mappings.find((m) => m.id === itemId) || mappings[index] || null;
    const candidateId = randomUUID();
    const passageIds = mapping?.passage_id ? [mapping.passage_id] : [];
    const phash = phashMap[srcPath] || phashMap[destPath] || '';

    candidates.push({
      candidate_id: candidateId,
      kind: 'image',
      title: `Flow · ${itemId}`,
      description: mapping?.prompt || `Sortie Google Flow pour ${itemId}.`,
      rationale: mapping?.visual_brief
        ? `Illustration Google Flow pour beat : ${mapping.visual_brief}`
        : `Illustration Google Flow générée pour le lot ${job.job_id}.`,
      recommendation_role: candidates.length === 0 ? 'recommended' : 'alternative',
      query: mapping?.prompt || '',
      source_url: String(job.flow_project_url || ''),
      provider: 'Google Flow (CEF)',
      creator: 'Google Flow',
      license: 'Google Flow session output',
      declared_use: 'own_or_licensed',
      credit: 'Google Flow',
      media_path: destPath,
      media_sha256: sha256,
      media_duration_us: 0,
      media_width: meta.width,
      media_height: meta.height,
      media_fps_num: 0,
      media_fps_den: 1,
      passage_ids: passageIds,
      source_skill: 'google_flow_images',
      perceptual_hash: phash,
      ai_generated: true,
      linked_clip_id: null,
    });

    if (
      mapping &&
      Number.isInteger(mapping.start_us) &&
      Number.isInteger(mapping.end_us) &&
      mapping.end_us > mapping.start_us
    ) {
      placements.push({
        placement_id: randomUUID(),
        candidate_id: candidateId,
        passage_ids: passageIds,
        start_us: mapping.start_us,
        end_us: Math.min(mapping.end_us, mapping.start_us + 6_000_000),
        source_in_us: 0,
        auto_approve: false,
      });
    }

    collected.push({
      id: itemId,
      source_path: srcPath,
      media_path: destPath,
      relative_hub_path: path.relative(path.resolve(mediaRoot), destPath).replaceAll('\\', '/'),
      sha256,
      mime: meta.mime,
      width: meta.width,
      height: meta.height,
      perceptual_hash: phash,
      candidate_id: candidateId,
      passage_ids: passageIds,
    });
  }

  const receipt = {
    schema_version: 1,
    format: 'track-content-flow-collect-receipt-v1',
    job_id: job.job_id,
    desktop_project_id: job.desktop_project_id,
    folder_id: folderId,
    flow_project_url: job.flow_project_url,
    collected_at: new Date().toISOString(),
    collected_count: collected.length,
    expected_count: expectedIds.length,
    items: collected,
  };
  const receiptPath = path.join(receiptsDir, `${safeSlug(job.job_id)}.receipt.json`);
  await writeFile(receiptPath, JSON.stringify(receipt, null, 2) + '\n', 'utf8');

  const importRequest = {
    schema_version: 1,
    project_id: job.desktop_project_id,
    expected_revision: Number(expectedRevision),
    request_id: requestId,
    candidates,
    placements,
  };
  return { receipt, receiptPath, importRequest };
}
