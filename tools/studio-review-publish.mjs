#!/usr/bin/env node
import { createHash, randomUUID } from 'node:crypto';
import { mkdir, readFile, realpath, rename, writeFile } from 'node:fs/promises';
import { createReadStream } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { findExecutable, native, submit } from '../native/track-content-desktop/agent-control/core.mjs';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const REQUIRED_FRAMES_PER_SCENE = 12;
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');
async function hashFile(file) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest('hex');
}
function inside(root, candidate) {
  const relative = path.relative(root, candidate);
  if (!relative || relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) throw new Error('Le dépôt Studio doit rester dans le dossier canonique du projet.');
}

export async function readReviewManifest(manifestPath, projectId, { repositoryRoot = ROOT } = {}) {
  if (path.isAbsolute(manifestPath) || manifestPath.split(/[\\/]/u).includes('..')) throw new Error('Manifeste relatif au dépôt requis.');
  const file = await realpath(path.resolve(repositoryRoot, manifestPath));
  const relative = path.relative(path.join(repositoryRoot, 'project'), file).split(path.sep);
  if (!/^\d{8,}$/u.test(relative[0] || '') || relative[1] !== 'production') throw new Error('Manifeste requis sous project/<id>/production/.');
  const root = await realpath(path.join(repositoryRoot, 'project', relative[0]));
  inside(root, file);
  const bytes = await readFile(file);
  if (bytes.length > 256 * 1024) throw new Error('Manifeste de revue supérieur à 256 Kio.');
  const manifest = JSON.parse(bytes);
  if (manifest.format !== 'track-content-studio-review-v2' || manifest.schemaVersion !== 2 || manifest.projectId !== projectId) throw new Error('Manifeste de revue v2 et projectId exact requis. Chaque scène doit présenter douze frames distinctes.');
  const info = await readFile(path.join(root, 'Info.md'), 'utf8');
  const identity = info.split(/\r?\n/u).find((line) => line.startsWith('- Identifiant Studio (`projectId`) : '));
  if (identity?.match(/ : `([^`]+)`$/u)?.[1] !== projectId) throw new Error('Le projectId ne correspond pas au dossier canonique Info.md.');
  if (!/^[\w.-]{1,120}$/u.test(manifest.agentId || '')) throw new Error('agentId explicite requis.');
  if (!['design', 'video', 'frame', 'timeline'].includes(manifest.view || 'design')) throw new Error('Vue Studio invalide.');
  const scenes = manifest.scenes || [], videos = manifest.videos || [];
  if (!Array.isArray(scenes) || !Array.isArray(videos) || scenes.length > 200 || videos.length > 20 || !(scenes.length + videos.length)) throw new Error('De 1 à 200 scènes ou de 1 à 20 vidéos requises.');
  const resolveMedia = async (entry, extension) => {
    if (typeof entry.path !== 'string' || path.isAbsolute(entry.path)) throw new Error('Chemin média relatif au projet requis.');
    const media = await realpath(path.resolve(root, entry.path));
    inside(root, media);
    if (!extension.test(media)) throw new Error('Type de média incompatible avec le Studio.');
    const sha256 = await hashFile(media);
    if (entry.sha256 && entry.sha256 !== sha256) throw new Error('Le média a changé depuis le manifeste de revue.');
    return { ...entry, file: media, sha256 };
  };
  const resolvedScenes = [];
  for (const [index, scene] of scenes.entries()) {
    if (scene.order !== index + 1 || !scene.title?.trim()) throw new Error('Chaque scène doit avoir un ordre 1 à N et un titre.');
    if (!Array.isArray(scene.frames) || scene.frames.length !== REQUIRED_FRAMES_PER_SCENE) throw new Error(`La scène ${scene.order} doit contenir exactement ${REQUIRED_FRAMES_PER_SCENE} frames distinctes.`);
    const hashes = new Set();
    const frames = [];
    for (const [frameIndex, frame] of scene.frames.entries()) {
      if (frame.order !== frameIndex + 1 || !frame.intent?.trim() || !frame.visualRationale?.trim() || !frame.motionPlan?.trim()) throw new Error(`Les frames de la scène ${scene.order} doivent être ordonnées de 1 à ${REQUIRED_FRAMES_PER_SCENE} et avoir une intention, une direction visuelle et un mouvement.`);
      const resolved = await resolveMedia(frame, /\.(?:png|jpe?g|webp)$/iu);
      if (hashes.has(resolved.sha256)) throw new Error(`La scène ${scene.order} contient deux fois la même image; ses douze frames doivent être distinctes.`);
      hashes.add(resolved.sha256);
      frames.push(resolved);
    }
    resolvedScenes.push({ ...scene, frames });
  }
  const resolvedVideos = [];
  for (const video of videos) {
    if (!video.name?.trim()) throw new Error('Chaque vidéo doit avoir un nom de rendu.');
    resolvedVideos.push(await resolveMedia(video, /\.mp4$/iu));
  }
  const fingerprint = digest(Buffer.concat([bytes, Buffer.from(JSON.stringify({ scenes: resolvedScenes.map((scene) => scene.frames.map((frame) => frame.sha256)), videos: resolvedVideos.map((video) => video.sha256) }))]));
  return { manifest, file, root, sha256: digest(bytes), fingerprint, scenes: resolvedScenes, videos: resolvedVideos };
}

export async function publishReview({ manifestPath, projectId, executable }) {
  const review = await readReviewManifest(manifestPath, projectId);
  const binary = executable || await findExecutable();
  const directory = `${review.file}.studio-requests`;
  await mkdir(directory, { recursive: true });
  const receiptFile = `${review.file}.studio-receipt.json`;
  const receipts = [];
  const frozenCall = async (key, args, makeRequest) => {
    const requestPath = path.join(directory, `${review.fingerprint.slice(0, 20)}-${key}.json`);
    let request;
    try { request = JSON.parse(await readFile(requestPath, 'utf8')); }
    catch (error) {
      if (error.code !== 'ENOENT') throw error;
      const sceneFrameKey = /^scene-(\d+)-frame-(\d+)$/u.exec(key);
      const media = sceneFrameKey
        ? review.scenes.find((scene) => scene.order === Number(sceneFrameKey[1]))?.frames.find((frame) => frame.order === Number(sceneFrameKey[2]))
        : key.startsWith('video-') ? review.videos[Number(key.slice(6)) - 1] : null;
      const legacyPath = path.join(directory, `${review.sha256.slice(0, 20)}-${key}.json`);
      try {
        const previous = JSON.parse(await readFile(legacyPath, 'utf8'));
        if (previous.project_id === projectId && previous.agent_id === review.manifest.agentId
          && (!media || (previous.sha256 === media.sha256 && path.resolve(previous.source_path || previous.path) === media.file))) request = previous;
      } catch (legacyError) { if (legacyError.code !== 'ENOENT') throw legacyError; }
      request ||= await makeRequest();
      await writeFile(requestPath, `${JSON.stringify(request, null, 2)}\n`, { flag: 'wx' });
    }
    const result = await native(binary, [...args, requestPath], { timeoutMs: 120_000 });
    receipts.push({ key, request_id: request.request_id, result });
    return result;
  };

  let board = (await native(binary, ['editing-studio', 'design', 'board', projectId])).board;
  if (review.scenes.length) {
    const samePlan = board.scenes.length === review.scenes.length && review.scenes.every((scene) => board.scenes.some((existing) => existing.sequence === scene.order && existing.title === scene.title));
    const planned = samePlan ? { plan: { scenes: board.scenes } } : await frozenCall('plan', ['editing-studio', 'design', 'plan'], async () => ({
      schema_version: 1, request_id: randomUUID(), project_id: projectId,
      agent_id: review.manifest.agentId, expected_board_revision: board.revision,
      scenes: review.scenes.map((scene) => ({ scene_id: board.scenes.find((existing) => existing.sequence === scene.order)?.scene_id || null, sequence: scene.order, title: scene.title })),
    }));
    if (samePlan) receipts.push({ key: 'plan', status: 'already_current', boardRevision: board.revision });
    for (const scene of review.scenes) {
      for (const frame of scene.frames) {
        const key = `scene-${scene.order}-frame-${frame.order}`;
        const currentBoard = (await native(binary, ['editing-studio', 'design', 'board', projectId])).board;
        const currentScene = currentBoard.scenes.find((candidate) => candidate.sequence === scene.order);
        const currentFrame = currentScene?.frames.find((candidate) => candidate.sequence === frame.order)?.current;
        if (currentScene?.title === scene.title && currentFrame?.image_available && currentFrame.sha256 === frame.sha256
          && currentFrame.intent === frame.intent && currentFrame.visual_rationale === frame.visualRationale && currentFrame.motion_plan === frame.motionPlan) {
          receipts.push({ key, status: 'already_current', revisionId: currentFrame.revision_id });
          continue;
        }
        await frozenCall(key, ['editing-studio', 'design', 'present'], async () => {
          const current = (await native(binary, ['editing-studio', 'design', 'board', projectId])).board;
          const target = planned.plan.scenes.find((candidate) => candidate.sequence === scene.order);
          const existing = current.scenes.find((candidate) => candidate.scene_id === target.scene_id);
          return {
            schema_version: 1, request_id: randomUUID(), project_id: projectId,
            scene_id: target.scene_id, scene_order: scene.order, scene_title: scene.title,
            frame_id: existing?.frames.find((candidate) => candidate.sequence === frame.order)?.frame_id || null,
            frame_order: frame.order, expected_board_revision: current.revision,
            source_path: frame.file, sha256: frame.sha256, intent: frame.intent,
            visual_rationale: frame.visualRationale, motion_plan: frame.motionPlan,
            origin: 'agent', agent_id: review.manifest.agentId,
          };
        });
      }
    }
  }
  for (const [index, video] of review.videos.entries()) {
    const renders = (await native(binary, ['editing-studio', 'renders', projectId, '0', '100'])).renders;
    const existing = video.renderId ? renders.find((render) => render.render_id === video.renderId) : renders.find((render) => render.name === video.name);
    if (video.renderId && !existing) throw new Error('Le renderId demandé ne figure pas dans la bibliothèque de ce projet.');
    if (existing) {
      const versions = (await native(binary, ['editing-studio', 'versions', projectId, existing.render_id, '0', '100'])).versions;
      const matching = versions.find((version) => version.sha256 === video.sha256);
      if (matching && await hashFile(matching.storage_path) === video.sha256) {
        receipts.push({ key: `video-${index + 1}`, status: 'already_published', renderId: existing.render_id, versionId: matching.version_id });
        continue;
      }
    }
    await frozenCall(`video-${index + 1}`, ['editing-studio', 'present'], async () => {
      return {
        schema_version: 1, request_id: randomUUID(), project_id: projectId,
        render_id: existing?.render_id || null, name: video.name,
        expected_previous_version_id: existing?.latest_version?.version_id || null,
        path: video.file, sha256: video.sha256, origin: 'agent', agent_id: review.manifest.agentId,
      };
    });
  }
  board = (await native(binary, ['editing-studio', 'design', 'board', projectId])).board;
  for (const scene of review.scenes) {
    const currentScene = board.scenes.find((candidate) => candidate.sequence === scene.order);
    if (currentScene?.title !== scene.title) throw new Error('Une scène du Studio ne correspond plus à la proposition déposée. Relire la planche avant approbation.');
    for (const frame of scene.frames) {
      const current = currentScene.frames.find((candidate) => candidate.sequence === frame.order)?.current;
      if (current?.sha256 !== frame.sha256 || !current.image_available
        || current.intent !== frame.intent || current.visual_rationale !== frame.visualRationale || current.motion_plan !== frame.motionPlan) throw new Error(`La frame ${frame.order} de la scène ${scene.order} ne correspond plus à la proposition déposée. Relire la planche avant approbation.`);
    }
  }
  let reveal = null;
  try {
    reveal = await submit(binary, { command: { action: 'studio_reveal', project_id: projectId, view: review.manifest.view || 'design' } }, { agentId: review.manifest.agentId });
  } catch (error) { reveal = { status: 'not_revealed', reason: error.message, published: true }; }
  const result = {
    format: 'track-content-studio-review-receipt-v1', schemaVersion: 1, status: 'in_review', projectId,
    manifestSha256: review.sha256, inputFingerprint: review.fingerprint, sceneCount: review.scenes.length,
    frameCount: review.scenes.reduce((sum, scene) => sum + scene.frames.length, 0), videoCount: review.videos.length,
    boardRevision: board.revision, canApprove: board.can_approve, approvalCurrent: board.approval_current,
    receipts, reveal, completedAt: new Date().toISOString(),
  };
  const temporary = `${receiptFile}.${randomUUID()}.tmp`;
  await writeFile(temporary, `${JSON.stringify(result, null, 2)}\n`, { flag: 'wx' });
  await rename(temporary, receiptFile);
  return { status: result.status, projectId, sceneCount: result.sceneCount, frameCount: result.frameCount, videoCount: result.videoCount, boardRevision: result.boardRevision, canApprove: result.canApprove, revealStatus: reveal.status, receipt: receiptFile };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const values = process.argv.slice(2);
  if (values.length !== 4 || values[0] !== '--project-id' || values[2] !== '--manifest') throw new Error('Options : --project-id <id> --manifest <project/.../review.json>.');
  if (process.env.TRACK_AGENT_SCRIPT_ID !== 'video.studio-review-publish' || !process.env.TRACK_AGENT_SCRIPT_RUN_ID) throw new Error('Le dépôt de revue passe par le gestionnaire de scripts autorisé.');
  console.log(JSON.stringify(await publishReview({ projectId: values[1], manifestPath: values[3] })));
}
