import { createHash, randomUUID } from 'node:crypto';
import { copyFile, mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import path from 'node:path';

const ALLOWED_VIDEO_EXTENSIONS = new Set(['.mp4', '.webm', '.mov']);

export function detectVideoFormatFromHeader(buffer) {
  if (!Buffer.isBuffer(buffer) || buffer.length < 12) {
    throw new Error('Fichier vidéo trop court ou illisible.');
  }
  // ISO BMFF / MP4 / MOV ('ftyp' at offset 4)
  if (buffer.subarray(4, 8).toString('ascii') === 'ftyp') {
    const brand = buffer.subarray(8, 12).toString('ascii');
    if (brand === 'qt  ') {
      return { ext: '.mov', mime: 'video/quicktime' };
    }
    return { ext: '.mp4', mime: 'video/mp4' };
  }
  // WebM / Matroska EBML header 0x1A 0x45 0xDF 0xA3
  if (buffer[0] === 0x1a && buffer[1] === 0x45 && buffer[2] === 0xdf && buffer[3] === 0xa3) {
    return { ext: '.webm', mime: 'video/webm' };
  }
  throw new Error('En-tête vidéo non pris en charge (MP4, MOV ou WebM attendu).');
}

function safeSlug(value) {
  return (
    String(value || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/gu, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/gu, '-')
      .replace(/^-+|-+$/gu, '')
      .slice(0, 64) || 'ai-video'
  );
}

export async function collectAiVideoOutputs({
  jobId,
  folderId,
  providerId,
  modelId = '',
  commercialStatus = 'verified_commercial',
  hasEmbeddedAiAudio = true,
  needsEndcardTrimMs = 0,
  files,
  mediaRoot,
  projectRoot,
  requestId = randomUUID(),
}) {
  if (!/^\d{8,}$/u.test(String(folderId || ''))) {
    throw new Error('folderId numérique (>= 8 chiffres) requis.');
  }
  if (!Array.isArray(files) || files.length === 0) {
    throw new Error('Au moins un fichier vidéo est requis.');
  }
  if (!mediaRoot || !projectRoot) {
    throw new Error('mediaRoot et projectRoot explicites requis.');
  }

  const aiVideosDir = path.join(path.resolve(mediaRoot), folderId, '02_generations', 'ai_videos');
  const receiptsDir = path.join(path.resolve(projectRoot), folderId, 'production', 'ai-video-jobs');
  await mkdir(aiVideosDir, { recursive: true });
  await mkdir(receiptsDir, { recursive: true });

  const collected = [];
  for (let index = 0; index < files.length; index += 1) {
    const srcPath = path.resolve(files[index]);
    const info = await stat(srcPath);
    if (!info.isFile() || info.size === 0) {
      throw new Error(`Fichier vidéo vide ou absent : ${srcPath}`);
    }
    const extHint = path.extname(srcPath).toLowerCase();
    if (extHint && !ALLOWED_VIDEO_EXTENSIONS.has(extHint)) {
      throw new Error(`Extension vidéo non autorisée : ${srcPath}`);
    }
    const bytes = await readFile(srcPath);
    const meta = detectVideoFormatFromHeader(bytes);
    const sha256 = createHash('sha256').update(bytes).digest('hex');
    const slug = safeSlug(`${jobId || 'clip'}-${index + 1}`);
    const destName = `${slug}_${sha256.slice(0, 8)}${meta.ext}`;
    const destPath = path.join(aiVideosDir, destName);
    await copyFile(srcPath, destPath);

    const provenance = {
      schemaVersion: 1,
      providerId: String(providerId || 'unknown'),
      modelId: String(modelId || ''),
      originKind: 'ai_video',
      commercialStatus,
      licenseSpdx: commercialStatus === 'verified_commercial' ? 'COMMERCIAL_VERIFIED' : 'NON_COMMERCIAL',
      generationMethod: 'ai_generative',
      hasEmbeddedAiAudio: Boolean(hasEmbeddedAiAudio),
      needsEndcardTrimMs: Number(needsEndcardTrimMs) || 0,
      watermarkStatus: Number(needsEndcardTrimMs) > 0 ? 'visible_endcard' : 'clean',
      outputRelativeMediaPath: `02_generations/ai_videos/${destName}`,
      outputSha256: sha256,
    };
    const receiptPath = path.join(receiptsDir, `${slug}_${sha256.slice(0, 8)}.provenance.json`);
    await writeFile(receiptPath, `${JSON.stringify(provenance, null, 2)}\n`, 'utf8');

    collected.push({
      destPath,
      receiptPath,
      sha256,
      bytes: info.size,
      mime: meta.mime,
      provenance,
    });
  }

  return {
    schema_version: 1,
    request_id: requestId,
    folder_id: folderId,
    collected_count: collected.length,
    collected,
  };
}
