#!/usr/bin/env node
/**
 * Orchestrateur batch réutilisable d'acquisition A-roll & B-roll (images + vidéos) pour Track Content.
 *
 * Unifie en une seule commande agent :
 * 1. Pixabay Vidéo & Photo API en CLI directe (clé protégée dans le Keyring Windows via Rust `sites submit --execute-now`)
 * 2. Archives publiques sans clé (Wikimedia Commons, Internet Archive / Prelinger, NASA, Library of Congress, Met Museum, AIC)
 * 3. Découpe courte HTTP Range + hygiène mono-plan PySceneDetect + mode A-roll (audio conservé / nettoyage des silences EDL)
 * 4. Stockage canonique dans `medias/<folderId>/01_sources/{b-roll,images}/`, reçus JSON, table de crédits Markdown,
 *    manifeste `track-content-media-acquisition-v1` et planche-contact visuelle PNG (`inspect-sheet`).
 */
import { randomUUID } from 'node:crypto';
import { execFile } from 'node:child_process';
import { access, mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import {
  searchArtInstituteChicago,
  searchInternetArchive,
  searchLibraryOfCongress,
  searchMetMuseum,
  searchNasa,
  searchWikimedia,
} from './media-archive-search.mjs';
import { ensureProjectMediaTree, getMediaRoot, getProjectMediaDir } from './media-path-resolver.mjs';
import { acquireAsset, inferMediaExtension, sha256File, validateAsset } from './media-research-core.mjs';
import { buildImportFromAcquisition } from './script-visuals-orchestrator.mjs';
import { resolvePrimaryWorktreeRoot } from './worktree-runtime.mjs';

const execFileAsync = promisify(execFile);
const REPO_ROOT = path.resolve(fileURLToPath(new URL('../', import.meta.url)));
const PRIMARY_ROOT = resolvePrimaryWorktreeRoot(REPO_ROOT);
const PROJECT_ROOT = path.resolve(process.env.TRACK_CONTENT_PROJECT_ROOT || path.join(PRIMARY_ROOT, 'project'));

function slugify(value, maxLen = 56) {
  return (
    String(value || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/gu, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/gu, '-')
      .replace(/^-+|-+$/gu, '')
      .slice(0, maxLen) || 'scene'
  );
}

function todayIsoDate() {
  return new Date().toISOString().slice(0, 10);
}

async function resolvePythonBinary() {
  const candidates = [
    path.join(PRIMARY_ROOT, '.venv-web-research', 'Scripts', 'python.exe'),
    path.join(REPO_ROOT, '.venv-web-research', 'Scripts', 'python.exe'),
    path.join(PRIMARY_ROOT, '.venv-web-research', 'bin', 'python'),
  ];
  for (const candidate of candidates) {
    try {
      await access(candidate);
      return candidate;
    } catch {
      // Try next candidate.
    }
  }
  return 'python';
}

async function resolveDesktopBinary() {
  const override = String(process.env.TRACK_CONTENT_DESKTOP_BIN || '').trim();
  const candidates = [
    ...(override ? [path.resolve(override)] : []),
    path.join(REPO_ROOT, 'native', 'track-content-desktop', 'target', 'debug', 'track-content-desktop.exe'),
    path.join(REPO_ROOT, 'native', 'track-content-desktop', 'target', 'release', 'track-content-desktop.exe'),
    path.join(PRIMARY_ROOT, 'native', 'track-content-desktop', 'target', 'debug', 'track-content-desktop.exe'),
    path.join(PRIMARY_ROOT, 'native', 'track-content-desktop', 'track-content-desktop.exe'),
  ];
  for (const bin of candidates) {
    try {
      await access(bin);
      return bin;
    } catch {
      // Continue searching.
    }
  }
  return null;
}

export async function resolveProjectIdentity(idOrFolder) {
  const raw = String(idOrFolder || '').trim();
  if (!raw) throw new Error('--project-id (<projet-...> ou <folderId 8 chiffres>) est requis.');

  if (/^\d{8,}$/u.test(raw)) {
    const infoPath = path.join(PROJECT_ROOT, raw, 'Info.md');
    const info = await readFile(infoPath, 'utf8');
    const match = info.match(/Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/u);
    return { folderId: raw, projectId: match?.[1]?.trim() || raw };
  }

  const entries = await readdir(PROJECT_ROOT, { withFileTypes: true });
  for (const entry of entries) {
    if (!entry.isDirectory() || !/^\d{8,}$/u.test(entry.name)) continue;
    const infoPath = path.join(PROJECT_ROOT, entry.name, 'Info.md');
    try {
      const info = await readFile(infoPath, 'utf8');
      if (info.includes(`\`${raw}\``)) {
        return { folderId: entry.name, projectId: raw };
      }
    } catch {
      // Ignore unreadable folders.
    }
  }
  throw new Error(`Impossible de résoudre le dossier canonique dans ${PROJECT_ROOT} pour : ${raw}`);
}

async function callDesktopSites(desktopBin, subArgs) {
  if (!desktopBin) return null;
  const { stdout } = await execFileAsync(desktopBin, ['--compact', 'sites', ...subArgs], {
    cwd: REPO_ROOT,
    windowsHide: true,
    timeout: 95_000,
    maxBuffer: 8 * 1024 * 1024,
  });
  return JSON.parse(stdout.trim());
}

async function checkPixabayReady(desktopBin, projectId, tempDir) {
  if (!desktopBin || !projectId.startsWith('projet-')) return false;
  const reqFile = path.join(tempDir, `preflight-${randomUUID()}.json`);
  const payload = {
    schema_version: 1,
    request_id: `preflight-${randomUUID()}`,
    project_id: projectId,
    provider: 'pixabay',
    action: 'media.search',
    params: { media_type: 'videos', query: 'technology', per_page: 3, page: 1 },
  };
  await writeFile(reqFile, JSON.stringify(payload), 'utf8');
  try {
    const res = await callDesktopSites(desktopBin, ['preflight', reqFile]);
    return Boolean(res?.ready);
  } catch {
    return false;
  } finally {
    await rm(reqFile, { force: true }).catch(() => {});
  }
}

async function searchPixabayViaCli(desktopBin, projectId, query, mediaType, limit, tempDir) {
  const reqFile = path.join(tempDir, `px-${randomUUID()}.json`);
  const requestId = `px-${mediaType}-${slugify(query, 24)}-${randomUUID().slice(0, 8)}`;
  const payload = {
    schema_version: 1,
    request_id: requestId,
    project_id: projectId,
    provider: 'pixabay',
    action: 'media.search',
    params: {
      media_type: mediaType,
      query: String(query).slice(0, 180),
      per_page: Math.max(3, Math.min(20, limit)),
      page: 1,
    },
  };
  await writeFile(reqFile, JSON.stringify(payload), 'utf8');
  try {
    const res = await callDesktopSites(desktopBin, ['submit', reqFile, '--execute-now']);
    const items = res?.job?.outputs?.items || [];
    const checkedAt = todayIsoDate();
    return items
      .filter((it) => typeof it?.download_url === 'string' && it.download_url.startsWith('https://'))
      .map((it) => ({
        id: `pixabay-${mediaType === 'videos' ? 'vid' : 'img'}-${it.id}`,
        mediaId: String(it.id),
        provider: 'pixabay',
        kind: mediaType === 'videos' ? 'video' : 'image',
        title: String(it.title || `Pixabay ${it.id}`).slice(0, 160),
        creator: String(it.creator || 'Pixabay contributor'),
        sourceUrl: String(it.source_url || `https://pixabay.com/${mediaType === 'videos' ? 'videos' : 'photos'}/id-${it.id}/`).split('?')[0],
        downloadUrl: it.download_url,
        mime: it.mime_type || (mediaType === 'videos' ? 'video/mp4' : 'image/jpeg'),
        width: Number(it.width || 0) || null,
        height: Number(it.height || 0) || null,
        durationSeconds: Number(it.duration_seconds || 0) || null,
        licenseName: 'Pixabay Content License (Free commercial use)',
        licenseUrl: 'https://pixabay.com/service/license-summary/',
        licenseCheckedAt: checkedAt,
        urlObservedAt: checkedAt,
        usage: 'production_candidate',
      }));
  } finally {
    await rm(reqFile, { force: true }).catch(() => {});
  }
}

async function runPythonProcessor(pythonBin, subArgs) {
  const script = path.join(REPO_ROOT, 'tools', 'scene_media_processor.py');
  const { stdout } = await execFileAsync(pythonBin, [script, ...subArgs], {
    cwd: REPO_ROOT,
    windowsHide: true,
    timeout: 180_000,
    maxBuffer: 8 * 1024 * 1024,
  });
  return JSON.parse(stdout.trim());
}

const SHOT_LIST_ACQUIRABLE_METHODS = new Set(['video_broll', 'reuse_archive']);

// Attribution seule : toute clause NC, ND ou SA est refusée (même règle que scene_media_processor.py).
export function isStrictCcBy(license) {
  const text = String(license || '').toLowerCase();
  if (/non[\s-]*commercial|no[\s-]*deriv|share[\s-]*alike|\b(?:nc|nd|sa)\b/u.test(text)) return false;
  return /creative\s*commons\s+attribution|\bcc[\s-]by\b/u.test(text);
}

function declaredLicense(scene) {
  const licenseName = String(scene.licenseName || '').trim();
  const licenseUrl = String(scene.licenseUrl || '').trim();
  if (!licenseName || !/^https:\/\/\S+$/iu.test(licenseUrl)) return null;
  return { licenseName, licenseUrl, licenseBasis: 'declared' };
}

export function directSourceRefusal(scene) {
  if (!/^https:\/\//iu.test(String(scene.sourceUrl || ''))) return 'URL externe refusée : HTTPS requis.';
  if (!scene.useYtdlp && !declaredLicense(scene)) {
    return 'Licence non vérifiée : fournir licenseName + licenseUrl (HTTPS), ou useYtdlp sur une source CC BY.';
  }
  return null;
}

export function resolveDirectLicense(scene, clipMeta) {
  const detected = String(clipMeta?.detected_license || '').trim();
  if (detected) {
    return isStrictCcBy(detected)
      ? { licenseName: detected, licenseUrl: 'https://creativecommons.org/licenses/by/3.0/', licenseBasis: 'detected' }
      : null;
  }
  return declaredLicense(scene);
}

export function normalizeScenesInput({ opts, rawFilePayload = null }) {
  if (opts.query) {
    return [
      {
        sceneId: opts['scene-id'] || 'S001',
        query: opts.query,
        fallbacks: opts.fallback ? [opts.fallback] : [],
        role: opts.role || 'b_roll',
        prefer: opts.prefer || (opts.role === 'a_roll' ? 'video' : 'video'),
        durationSec: Number(opts['duration-sec'] || 5),
        startSec: Number(opts['start-sec'] || 0),
        passageIds: opts['passage-id'] ? [opts['passage-id']] : [],
        sourceVideoPath: opts['source-video'] || null,
        sourceUrl: opts['source-url'] || null,
        licenseName: opts['license-name'] || null,
        licenseUrl: opts['license-url'] || null,
        useYtdlp: Boolean(opts['use-ytdlp']),
        cleanSilence: Boolean(opts['clean-silence']),
        singleShot: !opts['no-single-shot'],
      },
    ];
  }

  if (rawFilePayload?.format === 'track-content-visual-routing-v1' && Array.isArray(rawFilePayload.beats)) {
    const mapped = [];
    for (const beat of rawFilePayload.beats) {
      if (['text_graphic', 'motion_graphic', 'flow_image'].includes(beat.target_medium)) continue;
      if (['kinetic_typography', 'schema_motion', 'flow_illustration'].includes(beat.visual_role)) continue;
      const preferImage = beat.target_medium === 'local_image' || beat.visual_role === 'archive_proof';
      const role = beat.visual_role === 'a_roll' ? 'a_roll' : 'b_roll';
      const durSec = Math.max(2.5, Math.min(8.0, Number(beat.duration_us || 5_000_000) / 1_000_000));
      mapped.push({
        sceneId: `S${String(beat.index).padStart(3, '0')}`,
        query: String(beat.visual_brief || beat.text || '').trim(),
        fallbacks: [],
        role,
        prefer: preferImage ? 'image' : 'video',
        durationSec: Number(durSec.toFixed(2)),
        startSec: 0,
        passageIds: beat.passage_id ? [beat.passage_id] : [],
        singleShot: true,
      });
    }
    return mapped;
  }

  // Liste de plans du Directeur Visuel : seuls les plans filmés ou d'archive sont à acquérir.
  if (
    rawFilePayload?.schemaVersion === 1 &&
    Array.isArray(rawFilePayload.scenes) &&
    rawFilePayload.scenes.some((s) => s?.generationMethod)
  ) {
    const shots = rawFilePayload.scenes.filter((s) => SHOT_LIST_ACQUIRABLE_METHODS.has(s?.generationMethod));
    if (!shots.length) throw new Error('Liste de plans sans aucune scène video_broll ou reuse_archive à acquérir.');
    return shots.map((s) => {
      const seconds = (Number(s.endUs) - Number(s.startUs)) / 1_000_000;
      const durationSec = Number.isFinite(seconds) ? Math.max(2, Math.min(12, seconds)) : 5;
      return {
        sceneId: String(s.sceneId),
        query: String(s.query || s.visualPromptOrQuery || s.narrationExcerpt || '').trim(),
        fallbacks: [],
        role: 'b_roll',
        prefer: 'video',
        durationSec: Number(durationSec.toFixed(3)),
        startSec: 0,
        passageIds: [],
        singleShot: true,
      };
    });
  }

  const list = Array.isArray(rawFilePayload) ? rawFilePayload : rawFilePayload?.scenes;
  if (!Array.isArray(list) || !list.length) {
    throw new Error('Aucune scène fournie : utiliser --query "...", --scenes-file <json> ou --from-routing <routing.json>.');
  }
  return list.map((s, idx) => ({
    sceneId: String(s.sceneId || `S${String(idx + 1).padStart(3, '0')}`),
    query: String(s.query || s.visualPromptOrQuery || '').trim(),
    fallbacks: Array.isArray(s.fallbacks) ? s.fallbacks.map(String) : [],
    providers: Array.isArray(s.providers) ? s.providers.map(String) : null,
    role: s.role === 'a_roll' ? 'a_roll' : 'b_roll',
    prefer: s.prefer === 'image' ? 'image' : 'video',
    durationSec: Math.max(1.0, Math.min(60.0, Number(s.durationSec || 5.0))),
    startSec: Math.max(0.0, Number(s.startSec || 0.0)),
    passageIds: Array.isArray(s.passageIds) ? s.passageIds : s.passageId ? [s.passageId] : [],
    sourceVideoPath: s.sourceVideoPath || null,
    sourceUrl: s.sourceUrl || null,
    licenseName: s.licenseName || null,
    licenseUrl: s.licenseUrl || null,
    useYtdlp: Boolean(s.useYtdlp),
    cleanSilence: Boolean(s.cleanSilence),
    singleShot: s.singleShot !== false,
  }));
}

const STOPWORDS = new Set([
  'the', 'and', 'for', 'with', 'from', 'into', 'over', 'shot', 'wide', 'close', 'macro',
  'view', 'scene', 'video', 'photo', 'image', 'les', 'des', 'une', 'dans', 'pour', 'avec', 'sur',
]);

function extractQueryTokens(query) {
  const rawWords = String(query || '').trim().split(/\s+/u).filter(Boolean);
  const acronyms = rawWords
    .map((w) => w.replace(/[^A-Za-z0-9]/gu, ''))
    .filter((w) => w.length >= 3 && w === w.toUpperCase() && /[A-Z]/u.test(w))
    .map((w) => w.toLowerCase());
  // Noms propres explicites : majuscule hors premier mot, ou mélange lettres/chiffres (n8n).
  const properNouns = rawWords
    .map((w, i) => ({ i, w: w.normalize('NFD').replace(/[\u0300-\u036f]/gu, '').replace(/[^A-Za-z0-9]/gu, '') }))
    .filter(({ i, w }) => (i > 0 && /^[A-Z]/u.test(w)) || (/[A-Za-z]/u.test(w) && /\d/u.test(w)))
    .map(({ w }) => w.toLowerCase());
  const tokens = String(query || '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/gu, '')
    .toLowerCase()
    .split(/[^a-z0-9]+/u)
    .filter((t) => t.length >= 3 && !STOPWORDS.has(t));
  return { tokens, acronyms, strong: new Set([...acronyms, ...properNouns]) };
}

export function isSemanticallyRelevant(candidate, query) {
  const { tokens, acronyms, strong } = extractQueryTokens(query);
  if (!tokens.length) return true;
  const hay = `${candidate.title || ''} ${candidate.creator || ''} ${candidate.sourceUrl || ''}`
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/gu, '')
    .toLowerCase();
  if (acronyms.length > 0 && candidate.provider === 'pixabay') {
    // Prevent generic stock engines from matching only a city tag while missing an explicit acronym (e.g. ASML).
    if (!acronyms.some((ac) => hay.includes(ac))) return false;
  }
  const unique = [...new Set(tokens)];
  const hits = unique.filter((t) => hay.includes(t));
  if (candidate.provider === 'pixabay' && unique.length >= 3) {
    return hits.length >= 2 || hits.some((t) => strong.has(t));
  }
  return hits.length >= 1;
}

function scoreCandidate(candidate, { aspect = '16:9', query = '' } = {}) {
  let score = 0;
  const { tokens } = extractQueryTokens(query);
  if (tokens.length) {
    const hay = `${candidate.title || ''} ${candidate.sourceUrl || ''}`
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/gu, '')
      .toLowerCase();
    const hits = tokens.filter((t) => hay.includes(t)).length;
    score += hits * 20;
  }
  const w = Number(candidate.width || 0);
  const h = Number(candidate.height || 0);
  if (w >= 1920 || h >= 1080) score += 30;
  else if (w >= 1280 || h >= 720) score += 20;
  else if (w > 0 && w < 640) score -= 20;

  if (w > 0 && h > 0) {
    const isLandscape = w >= h;
    if (aspect === '9:16' && !isLandscape) score += 25;
    else if (aspect !== '9:16' && isLandscape) score += 25;
    else score -= 10;
  }
  if (candidate.kind === 'video') {
    const dur = Number(candidate.durationSeconds || 0);
    if (dur >= 4 && dur <= 90) score += 15;
  }
  return score;
}

async function queryProvider(providerSpec, query, { desktopBin, projectId, pixabayReady, tempDir }) {
  const [provider, kind] = providerSpec.split(':');
  try {
    if (provider === 'pixabay') {
      if (!pixabayReady) return [];
      return await searchPixabayViaCli(
        desktopBin,
        projectId,
        query,
        kind === 'video' ? 'videos' : 'photos',
        8,
        tempDir,
      );
    }
    if (provider === 'wikimedia') return await searchWikimedia(query, { kind, limit: 8 });
    if (provider === 'nasa') return await searchNasa(query, { kind, limit: 6 });
    if (provider === 'internet-archive') return await searchInternetArchive(query, { limit: 5 });
    if (provider === 'loc') return await searchLibraryOfCongress(query, { kind, limit: 6 });
    if (provider === 'met-museum' && kind === 'image') return await searchMetMuseum(query, { limit: 5 });
    if (provider === 'art-institute-chicago' && kind === 'image') return await searchArtInstituteChicago(query, { limit: 5 });
  } catch {
    return [];
  }
  return [];
}

function defaultProviderCascade(scene, pixabayReady) {
  if (Array.isArray(scene.providers) && scene.providers.length) {
    return scene.providers;
  }
  if (scene.role === 'a_roll') {
    return ['internet-archive:video', 'nasa:video', 'wikimedia:video'];
  }
  if (scene.prefer === 'image') {
    return [
      'wikimedia:image',
      ...(pixabayReady ? ['pixabay:image'] : []),
      'loc:image',
      'nasa:image',
      'met-museum:image',
      'art-institute-chicago:image',
    ];
  }
  return [
    ...(pixabayReady ? ['pixabay:video'] : []),
    'wikimedia:video',
    'nasa:video',
    'internet-archive:video',
    'wikimedia:image',
    ...(pixabayReady ? ['pixabay:image'] : []),
    'loc:image',
    'nasa:image',
  ];
}

async function writeReceiptFile(folderId, asset, filePath, mediaRoot, extra) {
  const receiptsDir = path.join(PROJECT_ROOT, folderId, 'production', 'media', 'receipts');
  await mkdir(receiptsDir, { recursive: true });
  const relPath = path.relative(mediaRoot, filePath).replaceAll('\\', '/');
  const receiptPath = path.join(receiptsDir, `${asset.id}.receipt.json`);
  const body = {
    schema_version: 1,
    assetId: asset.id,
    sceneId: asset.sceneId,
    role: asset.role,
    provider: asset.provider,
    title: asset.title,
    creator: asset.creator,
    licenseName: asset.licenseName,
    licenseUrl: asset.licenseUrl,
    sourceUrl: asset.sourceUrl,
    storage: 'media-hub',
    localPath: relPath,
    retrievedAt: new Date().toISOString(),
    ...extra,
  };
  await writeFile(receiptPath, `${JSON.stringify(body, null, 2)}\n`, 'utf8');
  return receiptPath;
}

function parseCliArgs(argv) {
  const opts = { aspect: '16:9', 'batch-name': 'scene-media' };
  const boolFlags = new Set([
    '--help',
    '-h',
    '--clean-silence',
    '--no-single-shot',
    '--full-download',
    '--prepare-studio-import',
    '--new-chronology',
    '--auto-approve',
    '--use-ytdlp',
  ]);
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (boolFlags.has(flag)) {
      opts[flag.replace(/^-+/u, '')] = true;
      continue;
    }
    if (!flag.startsWith('--') || argv[i + 1] === undefined) {
      throw new Error(`Argument invalide ou sans valeur : ${flag}`);
    }
    opts[flag.slice(2)] = argv[++i];
  }
  return opts;
}

export async function runSceneMediaAcquisition(opts) {
  const { folderId, projectId } = await resolveProjectIdentity(opts['project-id']);
  await ensureProjectMediaTree(folderId);
  const mediaRoot = getMediaRoot();
  const pythonBin = await resolvePythonBinary();
  const desktopBin = await resolveDesktopBinary();

  let rawFilePayload = null;
  const inputJsonPath = opts['scenes-file'] || opts['from-routing'];
  if (inputJsonPath) {
    rawFilePayload = JSON.parse(await readFile(path.resolve(REPO_ROOT, inputJsonPath), 'utf8'));
  }
  const scenes = normalizeScenesInput({ opts, rawFilePayload });
  if (scenes.length > 100) {
    throw new Error('Maximum 100 scènes par exécution batch.');
  }

  const tempDir = path.join(os.tmpdir(), `tc-scene-media-${randomUUID().slice(0, 8)}`);
  await mkdir(tempDir, { recursive: true });
  const batchSlug = slugify(opts['batch-name'] || 'scene-media', 40);
  const prodMediaDir = path.join(PROJECT_ROOT, folderId, 'production', 'media');
  await mkdir(prodMediaDir, { recursive: true });

  const usedIds = new Map();
  const usedUrls = new Set();
  const acquiredAssets = [];
  const inspectInputs = [];
  const arollEdls = [];
  const unresolved = [];

  try {
    const pixabayReady = await checkPixabayReady(desktopBin, projectId, tempDir);

    for (const scene of scenes) {
      // Case 1: Local A-roll video rush (silence clean EDL and/or clip slice)
      if (scene.sourceVideoPath) {
        const srcAbs = path.resolve(REPO_ROOT, scene.sourceVideoPath);
        const destName = `${scene.sceneId}_AROLL_${slugify(path.basename(srcAbs, path.extname(srcAbs)), 36)}.mp4`;
        const destPath = path.join(getProjectMediaDir(folderId, '01_sources/b-roll'), destName);
        let clipMeta;
        if (scene.cleanSilence) {
          const edlRes = await runPythonProcessor(pythonBin, [
            'clean-aroll',
            '--input',
            srcAbs,
            '--output-video',
            destPath,
          ]);
          arollEdls.push({ sceneId: scene.sceneId, ...edlRes });
          if (!edlRes.output_video) {
            unresolved.push({ sceneId: scene.sceneId, query: scene.query, reason: 'Aucun segment parlé conservé dans le rush.' });
            continue;
          }
          clipMeta = {
            sha256: await sha256File(destPath),
            width: edlRes.width,
            height: edlRes.height,
            duration_us: edlRes.duration_us,
          };
        } else {
          clipMeta = await runPythonProcessor(pythonBin, [
            'clip-video',
            '--source',
            srcAbs,
            '--output',
            destPath,
            '--start-sec',
            String(scene.startSec || 0),
            '--duration-sec',
            String(scene.durationSec),
            '--role',
            'a_roll',
          ]);
        }
        const relHub = path.relative(mediaRoot, destPath).replaceAll('\\', '/');
        const assetRecord = {
          id: `local-aroll-${slugify(scene.sceneId)}-${randomUUID().slice(0, 6)}`,
          sceneId: scene.sceneId,
          role: 'a_roll',
          kind: 'video',
          provider: 'local',
          title: path.basename(srcAbs),
          creator: 'Local Rush (Track Content)',
          sourceUrl: 'local://project-rush',
          downloadUrl: 'local://project-rush',
          licenseName: 'Own Production / Local Rush',
          licenseUrl: '',
          licenseCheckedAt: todayIsoDate(),
          urlObservedAt: todayIsoDate(),
          usage: 'production_candidate',
          mediaStorage: 'media-hub',
          localPath: relHub,
          sha256: clipMeta.sha256,
          durationUs: clipMeta.duration_us,
          width: clipMeta.width,
          height: clipMeta.height,
          passageIds: scene.passageIds,
        };
        acquiredAssets.push(assetRecord);
        inspectInputs.push({ ...assetRecord, filePath: destPath });
        continue;
      }

      // Case 2: Direct external URL clip (e.g. CC-BY speech A-roll or direct archive MP4)
      if (scene.sourceUrl) {
        const refuse = (reason) => unresolved.push({ sceneId: scene.sceneId, query: scene.query, reason });
        const refusal = directSourceRefusal(scene);
        if (refusal) {
          refuse(refusal);
          continue;
        }
        const destName = `${scene.sceneId}_${scene.role === 'a_roll' ? 'AROLL' : 'BROLL'}_direct_${randomUUID().slice(0, 6)}.mp4`;
        const destPath = path.join(getProjectMediaDir(folderId, '01_sources/b-roll'), destName);
        let clipMeta;
        try {
          clipMeta = await runPythonProcessor(pythonBin, [
          'clip-video',
          '--source',
          scene.sourceUrl,
          '--output',
          destPath,
          '--start-sec',
          String(scene.startSec || 0),
          '--duration-sec',
          String(scene.durationSec),
          '--role',
          scene.role,
          ...(scene.useYtdlp ? ['--use-ytdlp'] : []),
          ...(scene.singleShot && scene.role === 'b_roll' ? ['--single-shot'] : []),
          ]);
        } catch (error) {
          refuse(String(error?.stderr || error?.message || error).trim().slice(0, 400));
          continue;
        }
        const license = resolveDirectLicense(scene, clipMeta);
        if (!license) {
          await rm(destPath, { force: true });
          refuse(`Licence détectée non réutilisable : ${clipMeta.detected_license}`);
          continue;
        }
        const relHub = path.relative(mediaRoot, destPath).replaceAll('\\', '/');
        const assetRecord = {
          id: `direct-${slugify(scene.sceneId)}-${randomUUID().slice(0, 6)}`,
          sceneId: scene.sceneId,
          role: scene.role,
          kind: 'video',
          provider: scene.useYtdlp ? 'youtube-cc' : 'direct-https',
          title: `Extrait ${scene.sceneId}`,
          creator: 'Source externe vérifiée',
          sourceUrl: scene.useYtdlp ? scene.sourceUrl.split('&')[0] : scene.sourceUrl,
          downloadUrl: scene.sourceUrl,
          licenseName: license.licenseName,
          licenseUrl: license.licenseUrl,
          licenseCheckedAt: todayIsoDate(),
          urlObservedAt: todayIsoDate(),
          usage: 'production_candidate',
          mediaStorage: 'media-hub',
          localPath: relHub,
          sha256: clipMeta.sha256,
          durationUs: clipMeta.duration_us,
          width: clipMeta.width,
          height: clipMeta.height,
          fpsNum: clipMeta.fps_num,
          fpsDen: clipMeta.fps_den,
          passageIds: scene.passageIds,
        };
        await writeReceiptFile(folderId, assetRecord, destPath, mediaRoot, {
          sha256: clipMeta.sha256,
          bytes: clipMeta.bytes,
          licenseBasis: license.licenseBasis,
        });
        acquiredAssets.push(assetRecord);
        inspectInputs.push({ ...assetRecord, filePath: destPath });
        continue;
      }

      // Case 3: Multi-source search & acquisition cascade
      const queries = [scene.query, ...scene.fallbacks].map((q) => q.trim()).filter(Boolean);
      const cascade = defaultProviderCascade(scene, pixabayReady);
      let chosen = null;
      let matchedQuery = '';

      for (const q of queries) {
        for (const spec of cascade) {
          const candidates = await queryProvider(spec, q, { desktopBin, projectId, pixabayReady, tempDir });
          const available = candidates
            .filter(
              (c) =>
                !usedUrls.has(c.downloadUrl) &&
                (usedIds.get(c.id) || 0) < 1 &&
                isSemanticallyRelevant(c, q),
            )
            .sort((a, b) => scoreCandidate(b, { aspect: opts.aspect, query: q }) - scoreCandidate(a, { aspect: opts.aspect, query: q }));
          if (available.length > 0) {
            chosen = available[0];
            matchedQuery = q;
            break;
          }
        }
        if (chosen) break;
      }

      if (!chosen) {
        unresolved.push({ sceneId: scene.sceneId, query: scene.query });
        continue;
      }

      usedIds.set(chosen.id, (usedIds.get(chosen.id) || 0) + 1);
      usedUrls.add(chosen.downloadUrl);

      if (chosen.kind === 'video') {
        const prefix = scene.role === 'a_roll' ? `${scene.sceneId}_AROLL` : `${scene.sceneId}_BROLL`;
        const fileName = `${prefix}_${slugify(chosen.id, 42)}_cut.mp4`;
        const destPath = path.join(getProjectMediaDir(folderId, '01_sources/b-roll'), fileName);
        let clipMeta;

        if (opts['full-download']) {
          validateAsset({ ...chosen, localPath: `tmp/${fileName}` }, tempDir);
          const dlReceipt = await acquireAsset(chosen, destPath);
          const sha = await sha256File(destPath);
          clipMeta = { sha256: sha, bytes: dlReceipt.bytes, width: chosen.width || 0, height: chosen.height || 0, duration_us: Math.round((chosen.durationSeconds || scene.durationSec) * 1_000_000) };
        } else {
          const startOffset =
            chosen.provider === 'internet-archive' && Number(chosen.durationSeconds || 0) > 30
              ? 12.0
              : scene.startSec || 0.0;
          clipMeta = await runPythonProcessor(pythonBin, [
            'clip-video',
            '--source',
            chosen.downloadUrl,
            '--output',
            destPath,
            '--start-sec',
            String(startOffset),
            '--duration-sec',
            String(scene.durationSec),
            '--role',
            scene.role,
            ...(scene.singleShot && scene.role === 'b_roll' ? ['--single-shot'] : []),
          ]);
        }

        const relHub = path.relative(mediaRoot, destPath).replaceAll('\\', '/');
        const assetRecord = {
          ...chosen,
          sceneId: scene.sceneId,
          role: scene.role,
          query: matchedQuery,
          mediaStorage: 'media-hub',
          localPath: relHub,
          sha256: clipMeta.sha256,
          width: clipMeta.width || chosen.width || 0,
          height: clipMeta.height || chosen.height || 0,
          durationUs: clipMeta.duration_us || 0,
          fpsNum: clipMeta.fps_num || 0,
          fpsDen: clipMeta.fps_den || 1,
          passageIds: scene.passageIds,
        };
        await writeReceiptFile(folderId, assetRecord, destPath, mediaRoot, {
          sha256: clipMeta.sha256,
          bytes: clipMeta.bytes,
          acquisitionRoute: opts['full-download'] ? 'full_https_download' : 'ffmpeg_http_range_clip',
          shotHygiene: clipMeta.shot_hygiene || null,
        });
        acquiredAssets.push(assetRecord);
        inspectInputs.push({ ...assetRecord, filePath: destPath });
      } else {
        const ext = inferMediaExtension(chosen);
        const fileName = `${scene.sceneId}_IMG_${slugify(chosen.id, 42)}_raw${ext}`;
        const destPath = path.join(getProjectMediaDir(folderId, '01_sources/images'), fileName);
        validateAsset({ ...chosen, localPath: `tmp/${fileName}` }, tempDir);
        try {
          await access(destPath);
        } catch {
          await acquireAsset(chosen, destPath);
        }
        const sha = await sha256File(destPath);
        const relHub = path.relative(mediaRoot, destPath).replaceAll('\\', '/');
        const assetRecord = {
          ...chosen,
          sceneId: scene.sceneId,
          role: scene.role,
          query: matchedQuery,
          mediaStorage: 'media-hub',
          localPath: relHub,
          sha256: sha,
          requiresMotionAnimation: true,
          passageIds: scene.passageIds,
        };
        await writeReceiptFile(folderId, assetRecord, destPath, mediaRoot, {
          sha256: sha,
          acquisitionRoute: 'validated_https_download',
        });
        acquiredAssets.push(assetRecord);
        inspectInputs.push({ ...assetRecord, filePath: destPath });
      }
    }

    // Visual QA, perceptual hash (images + videos) & Contact Sheet PNG in shared media hub (keep project/<id>/production/ 100% textual)
    let inspection = { warnings: [], items: [], contact_sheet: null };
    const previewsDir = getProjectMediaDir(folderId, '04_rendus/previews_360p');
    await mkdir(previewsDir, { recursive: true });
    const contactSheetPath = path.join(previewsDir, `REVUE_SHEET_${batchSlug}_contact-sheet.png`);
    if (inspectInputs.length > 0) {
      const inspectReqPath = path.join(tempDir, 'inspect-input.json');
      await writeFile(inspectReqPath, JSON.stringify({ items: inspectInputs }, null, 2), 'utf8');
      inspection = await runPythonProcessor(pythonBin, [
        'inspect-sheet',
        '--input-json',
        inspectReqPath,
        '--contact-sheet',
        contactSheetPath,
      ]);
      const byId = new Map((inspection.items || []).map((it) => [it.id, it]));
      for (const asset of acquiredAssets) {
        const qa = byId.get(asset.id);
        if (qa) {
          asset.perceptualHash = qa.phash;
          asset.width = qa.width || asset.width;
          asset.height = qa.height || asset.height;
          asset.durationUs = asset.kind === 'video' ? (qa.duration_us || asset.durationUs || 0) : 0;
          asset.qualityOk = qa.quality_ok;
          asset.qualityWarnings = qa.quality_warnings;
        }
      }
    }

    // Write canonical acquisition manifest (compatible with script-visuals-orchestrator ingest-acquired)
    const manifestPath = path.join(prodMediaDir, `${batchSlug}-manifest.json`);
    const acquisitionManifest = {
      format: 'track-content-media-acquisition-v1',
      schemaVersion: 1,
      localProjectId: folderId,
      projectId,
      mediaStorage: 'media-hub',
      generatedAt: new Date().toISOString(),
      pixabayApiReady: pixabayReady,
      assets: acquiredAssets,
    };
    await writeFile(manifestPath, `${JSON.stringify(acquisitionManifest, null, 2)}\n`, 'utf8');

    // Write human-readable legal credits Markdown
    const creditsPath = path.join(prodMediaDir, `${batchSlug}-credits.md`);
    const creditLines = [
      `# Crédits Médias & Traçabilité Juridique — Dossier \`${folderId}\` (\`${batchSlug}\`)`,
      '',
      '| Scène | Rôle | Type | Fournisseur | Titre | Auteur | Licence | Fichier Hub (`medias/`) | Source |',
      '|---|---|---|---|---|---|---|---|---|',
      ...acquiredAssets.map(
        (a) =>
          `| \`${a.sceneId}\` | \`${a.role}\` | \`${a.kind}\` | \`${a.provider}\` | ${String(a.title).replace(/\|/gu, '·')} | ${String(a.creator).replace(/\|/gu, '·')} | ${a.licenseName} | \`${a.localPath}\` | ${a.sourceUrl} |`,
      ),
      '',
    ];
    await writeFile(creditsPath, creditLines.join('\n'), 'utf8');

    let studioImportPath = null;
    if (opts['prepare-studio-import'] && opts['expected-revision'] && acquiredAssets.length > 0) {
      const showDoc = opts['show-json']
        ? JSON.parse(await readFile(path.resolve(REPO_ROOT, opts['show-json']), 'utf8'))
        : null;
      const built = await buildImportFromAcquisition({
        acquisitionManifest,
        showDoc,
        folderId,
        projectId,
        expectedRevision: Number(opts['expected-revision']),
        compositionId: opts['composition-id'] || null,
        newChronology: Boolean(opts['new-chronology']),
        mediaRoot,
        autoApprove: Boolean(opts['auto-approve']),
      });
      studioImportPath = path.join(prodMediaDir, `${batchSlug}-studio-import.json`);
      await writeFile(studioImportPath, `${JSON.stringify(built.import_request, null, 2)}\n`, 'utf8');
    }

    return {
      schema_version: 1,
      ok: true,
      projectId,
      folderId,
      pixabayApiReady: pixabayReady,
      requestedSceneCount: scenes.length,
      acquiredCount: acquiredAssets.length,
      videoCount: acquiredAssets.filter((a) => a.kind === 'video').length,
      imageCount: acquiredAssets.filter((a) => a.kind === 'image').length,
      unresolved,
      arollEdls,
      qualityWarnings: inspection.warnings || [],
      manifestPath,
      creditsPath,
      contactSheetPath: inspection.contact_sheet || null,
      studioImportPath,
      assets: acquiredAssets.map((a) => ({
        sceneId: a.sceneId,
        id: a.id,
        role: a.role,
        kind: a.kind,
        provider: a.provider,
        title: a.title,
        license: a.licenseName,
        localPath: a.localPath,
        width: a.width,
        height: a.height,
        durationSec: a.kind === 'video' && a.durationUs ? Number((a.durationUs / 1_000_000).toFixed(3)) : null,
        sha256: a.sha256,
        phash: a.perceptualHash || null,
        qualityOk: a.qualityOk ?? true,
      })),
    };
  } finally {
    await rm(tempDir, { recursive: true, force: true }).catch(() => {});
  }
}

async function main() {
  const opts = parseCliArgs(process.argv.slice(2));
  if (opts.help || opts.h || !opts['project-id']) {
    console.log(
      'Usage:\n' +
        '  pnpm run video:scene-media --project-id <projet-... | folderId> --query "action subject shot" [--role b_roll|a_roll] [--prefer video|image] [--duration-sec 5] [--batch-name nom] [--source-url <https> (--license-name <nom> --license-url <https> | --use-ytdlp)]\n' +
        '  pnpm run video:scene-media --project-id <projet-... | folderId> --scenes-file <scenes.json> [--aspect 16:9|9:16] [--batch-name nom]\n' +
        '  pnpm run video:scene-media --project-id <projet-... | folderId> --from-routing <routing.json> [--prepare-studio-import --expected-revision <rev> --new-chronology]',
    );
    if (!opts.help && !opts.h) process.exitCode = 1;
    return;
  }
  const result = await runSceneMediaAcquisition(opts);
  process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    process.stderr.write(`${JSON.stringify({ schema_version: 1, ok: false, error: error?.message || String(error) })}\n`);
    process.exitCode = 1;
  });
}
