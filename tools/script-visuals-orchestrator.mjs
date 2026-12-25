#!/usr/bin/env node
/**
 * Orchestrateur de routage recherche & skills -> Visuels du script (Track Content).
 *
 * - plan-route : transforme les beats de `editing-studio script-visuals show` en
 *   plan d'action multi-matières relié aux skills spécialisés (Wikimedia, Stock,
 *   Internet Archive, Musées/NASA, Iconify SVG, Google Flow CEF, Motion Studio).
 * - ingest-acquired : vérifie les fichiers acquis dans le hub média, exécute la
 *   déduplication perceptuelle (`image-phash`) et génère un import JSON conforme à
 *   `script-visual-agent-import.v1.schema.json`.
 */
import { createHash, randomUUID } from 'node:crypto';
import { execFile } from 'node:child_process';
import { access, mkdir, readFile, realpath, stat, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { getMediaRoot } from './media-path-resolver.mjs';
import { searchArchiveMedia, toManifestAsset } from './media-archive-search.mjs';
import { inferMediaExtension } from './media-research-core.mjs';
import { prepareSvgSource } from './svg-asset-prepare.mjs';
import { resolvePrimaryWorktreeRoot } from './worktree-runtime.mjs';

const execFileAsync = promisify(execFile);
const REPO_ROOT = path.resolve(fileURLToPath(new URL('../', import.meta.url)));
const PRIMARY_ROOT = resolvePrimaryWorktreeRoot(REPO_ROOT);
const MAX_IMAGE_PLACEMENT_US = 6_000_000;
const PHASH_DUPLICATE_THRESHOLD = 6;

const SKILL_BY_ROLE_AND_MEDIUM = Object.freeze({
  archive_proof: 'search_wikimedia_archives',
  broll_action: 'search_stock_video_public',
  schema_motion: 'search_svg_vectors_icons',
  flow_illustration: 'google_flow_images',
  kinetic_typography: 'text_audio',
  a_roll: 'a_roll_direct',
  breathing: 'search_stock_video_public',
  video_clip: 'search_stock_video_public',
  local_image: 'search_wikimedia_archives',
  motion_graphic: 'search_svg_vectors_icons',
  flow_image: 'google_flow_images',
  text_graphic: 'text_audio',
});

export function resolveSkillForBeat(passage) {
  const explicit = String(passage?.recommended_skill || '').trim();
  if (explicit) return explicit;
  const role = String(passage?.visual_role || 'unspecified').trim();
  if (role !== 'unspecified' && SKILL_BY_ROLE_AND_MEDIUM[role]) {
    return SKILL_BY_ROLE_AND_MEDIUM[role];
  }
  const medium = String(passage?.target_medium || 'unspecified').trim();
  if (medium !== 'unspecified' && SKILL_BY_ROLE_AND_MEDIUM[medium]) {
    return SKILL_BY_ROLE_AND_MEDIUM[medium];
  }
  return 'web_media_research_router';
}

function buildSearchTerms(passage) {
  const raw = String(passage?.visual_brief || passage?.meaning || passage?.text || '').trim();
  return raw.replace(/\s+/gu, ' ').slice(0, 140);
}

export function buildProviderCommands(skill, passage, folderId = '<folderId>') {
  const terms = buildSearchTerms(passage);
  const quoted = JSON.stringify(terms || 'subject action wide shot');
  switch (skill) {
    case 'search_wikimedia_archives':
      return [
        `node tools/media-archive-search.mjs --provider wikimedia --query ${quoted} --kind image --limit 8`,
      ];
    case 'search_internet_archive':
      return [
        `node tools/media-archive-search.mjs --provider internet-archive --query ${quoted} --kind video --limit 8`,
      ];
    case 'search_open_museums_science':
      return [
        `node tools/media-archive-search.mjs --provider nasa --query ${quoted} --kind image --limit 8`,
        `node tools/openverse-image-search.mjs --query ${quoted} --license cc0,pdm --limit 8`,
      ];
    case 'search_svg_vectors_icons':
    case 'motion_studio':
      return [
        `node tools/media-archive-search.mjs --provider iconify --query ${quoted} --kind svg --output-svg medias/${folderId}/03_travail_scenes/assets_graphiques/icon.svg`,
        'editing-studio motion capabilities',
      ];
    case 'search_stock_video_public':
      return [
        `node native/track-content-desktop/agent-control.mjs --orientation horizontal broll-search pexels ${quoted}`,
        `node native/track-content-desktop/agent-control.mjs --resolution 4k broll-search pixabay ${quoted}`,
      ];
    case 'google_flow_images':
      return [
        `node native/track-content-desktop/agent-control.mjs flow-batch-plan --from-routing project/${folderId}/production/media/routing.json`,
      ];
    case 'text_audio':
      return ['editing-studio text-audio capabilities'];
    default:
      return [
        `node tools/media-archive-search.mjs --provider wikimedia --query ${quoted} --kind image --limit 8`,
        `node native/track-content-desktop/agent-control.mjs --orientation horizontal broll-search pexels ${quoted}`,
      ];
  }
}

export function routeBeat(passage, index = 0, { folderId = '<folderId>' } = {}) {
  const startUs = Number(passage?.start_us ?? 0);
  const endUs = Number(passage?.end_us ?? 0);
  const durationUs = Math.max(0, endUs - startUs);
  const skill = resolveSkillForBeat(passage);
  const targetMedium = String(passage?.target_medium || 'unspecified');
  const visualRole = String(passage?.visual_role || 'unspecified');
  const isImageMedium = ['local_image', 'flow_image'].includes(targetMedium)
    || ['archive_proof', 'flow_illustration'].includes(visualRole);

  const warnings = [];
  if (durationUs > 8_000_000 && !['a_roll', 'breathing'].includes(visualRole)) {
    warnings.push('Beat narratif > 8 s : découper en sous-beats de 3 à 6 s via split_passage_into_beats.');
  }
  if (isImageMedium && durationUs > MAX_IMAGE_PLACEMENT_US) {
    warnings.push('Image cible > 6 s : prévoir une coupe, une transition ou une couche GraphicClip/TextClip animée.');
  }
  if (!String(passage?.visual_brief || '').trim()) {
    warnings.push('visual_brief manquant : préciser action + sujet + cadrage + ambiance.');
  }

  return {
    index: index + 1,
    passage_id: passage.passage_id,
    act_id: passage.act_id || '',
    act_label: passage.act_label || '',
    start_us: startUs,
    end_us: endUs,
    duration_us: durationUs,
    text: passage.text,
    visual_role: visualRole,
    target_medium: targetMedium,
    skill,
    visual_brief: passage.visual_brief || '',
    requires_motion_animation: isImageMedium,
    recommended_motion: isImageMedium ? 'keyframes_zoom_pan_plus_transition_or_overlay' : null,
    provider_commands: buildProviderCommands(skill, passage, folderId),
    warnings,
  };
}

export function buildRoutingPlan(showDoc, { actId = null, folderId = '<folderId>' } = {}) {
  const passages = Array.isArray(showDoc?.passages) ? showDoc.passages : [];
  const filtered = actId
    ? passages.filter((p) => String(p.act_id || '') === actId)
    : passages;
  const beats = filtered.map((passage, index) => routeBeat(passage, index, { folderId }));
  const totalDurationUs = beats.reduce((sum, b) => sum + b.duration_us, 0);
  const minutes = totalDurationUs / 60_000_000;
  const bySkill = {};
  const byMedium = {};
  for (const beat of beats) {
    bySkill[beat.skill] = (bySkill[beat.skill] || 0) + 1;
    byMedium[beat.target_medium] = (byMedium[beat.target_medium] || 0) + 1;
  }
  return {
    schema_version: 1,
    format: 'track-content-visual-routing-v1',
    project_id: showDoc?.project_id || '',
    document_id: showDoc?.document_id || '',
    document_revision: showDoc?.document_revision ?? null,
    act_id: actId,
    summary: {
      beat_count: beats.length,
      total_duration_us: totalDurationUs,
      minimum_distinct_assets_required: Math.max(beats.length > 0 ? 1 : 0, Math.ceil(minutes * 4)),
      max_reuse_per_media: 2,
      max_static_image_exposure_us: MAX_IMAGE_PLACEMENT_US,
      zero_static_image_policy: true,
      by_skill: bySkill,
      by_medium: byMedium,
    },
    beats,
  };
}

export function computePhashHammingDistance(hexA, hexB) {
  const a = String(hexA || '').trim().toLowerCase();
  const b = String(hexB || '').trim().toLowerCase();
  if (!a || !b || a.length !== b.length || !/^[0-9a-f]+$/u.test(a) || !/^[0-9a-f]+$/u.test(b)) {
    return null;
  }
  let distance = 0;
  for (let i = 0; i < a.length; i += 1) {
    let x = parseInt(a[i], 16) ^ parseInt(b[i], 16);
    while (x) {
      distance += x & 1;
      x >>= 1;
    }
  }
  return distance;
}

async function sha256File(filePath) {
  const bytes = await readFile(filePath);
  return createHash('sha256').update(bytes).digest('hex');
}

async function runPhashPython(files) {
  if (!files.length) return {};
  const venvPy = path.join(PRIMARY_ROOT, '.venv-web-research', 'Scripts', 'python.exe');
  let pythonBin = 'python';
  try {
    await access(venvPy);
    pythonBin = venvPy;
  } catch {
    // Fallback to python in PATH if venv is not initialized.
  }
  const helper = path.join(REPO_ROOT, 'tools', 'web_research_py.py');
  const { stdout } = await execFileAsync(pythonBin, [helper, 'image-phash', '--files', ...files], {
    windowsHide: true,
    maxBuffer: 4 * 1024 * 1024,
  });
  const parsed = JSON.parse(stdout);
  const map = {};
  for (const item of parsed.items || []) {
    map[path.resolve(item.file)] = item.phash;
  }
  return map;
}

function resolveAcquisitionFilePath(asset, folderId, mediaRoot) {
  const raw = String(asset.localPath || '').replaceAll('\\', '/').replace(/^\.\//u, '');
  let normalized = raw;
  if (normalized.startsWith(`hub/${folderId}/`)) normalized = normalized.slice(4);
  if (normalized.startsWith(`medias/${folderId}/`)) normalized = normalized.slice(7);
  if (!normalized.startsWith(`${folderId}/`)) {
    throw new Error(`Le média ${asset.id} doit résider dans medias/${folderId}/.`);
  }
  const resolved = path.resolve(mediaRoot, normalized);
  const projectDir = path.resolve(mediaRoot, folderId);
  const rel = path.relative(projectDir, resolved);
  if (!rel || rel.startsWith('..') || path.isAbsolute(rel)) {
    throw new Error(`Chemin hors hub projet pour ${asset.id}.`);
  }
  return resolved;
}

export async function buildImportFromAcquisition({
  acquisitionManifest,
  showDoc = null,
  folderId,
  projectId,
  expectedRevision,
  compositionId = null,
  newChronology = false,
  mediaRoot = getMediaRoot(),
  phashMap = {},
  requestId = randomUUID(),
  autoApprove = false,
}) {
  if (!/^\d{8,}$/u.test(String(folderId || ''))) {
    throw new Error('--folder-id numérique (>= 8 chiffres) requis.');
  }
  const assets = Array.isArray(acquisitionManifest?.assets) ? acquisitionManifest.assets : [];
  if (!assets.length) {
    throw new Error('Le manifeste d’acquisition ne contient aucun média.');
  }
  const passageById = new Map((showDoc?.passages || []).map((p) => [p.passage_id, p]));
  const seenHashes = new Map();
  const seenPhashes = [];
  const candidates = [];
  const placements = [];
  const warnings = [];

  for (const asset of assets) {
    if (asset.usage === 'reference_only') {
      warnings.push(`Référence exclue du transfert : ${asset.id}`);
      continue;
    }
    const localFile = resolveAcquisitionFilePath(asset, folderId, mediaRoot);
    const realFile = await realpath(localFile);
    const info = await stat(realFile);
    if (!info.isFile() || info.size === 0) {
      throw new Error(`Fichier média introuvable ou vide : ${realFile}`);
    }
    const sha256 = await sha256File(realFile);
    const reuseCount = (seenHashes.get(sha256) || 0) + 1;
    if (reuseCount > 2) {
      warnings.push(`Doublon SHA-256 ignoré (>2 usages) : ${asset.id}`);
      continue;
    }
    seenHashes.set(sha256, reuseCount);

    const phash = phashMap[realFile] || phashMap[localFile] || asset.perceptualHash || '';
    if (phash) {
      const dup = seenPhashes.find((prev) => {
        const d = computePhashHammingDistance(prev.phash, phash);
        return d !== null && d <= PHASH_DUPLICATE_THRESHOLD;
      });
      if (dup) {
        warnings.push(`Quasi-doublon perceptuel détecté (${asset.id} ≈ ${dup.id}, phash ${phash}).`);
      }
      seenPhashes.push({ id: asset.id, phash });
    }

    const candidateId = asset.candidateId || randomUUID();
    const passageIds = Array.isArray(asset.passageIds)
      ? asset.passageIds
      : asset.passageId
        ? [asset.passageId]
        : [];

    candidates.push({
      candidate_id: candidateId,
      kind: asset.kind === 'video' ? 'video' : 'image',
      title: String(asset.title || asset.id).slice(0, 240),
      description: String(asset.description || asset.rationale || 'Média acquis via orchestrateur.'),
      rationale: String(asset.rationale || `Correspondance sémantique vérifiée (${asset.provider || 'archive'}).`),
      recommendation_role: candidates.length === 0 || asset.recommendationRole !== 'alternative'
        ? 'recommended'
        : 'alternative',
      query: String(asset.query || ''),
      source_url: String(asset.sourceUrl || ''),
      provider: String(asset.provider || ''),
      creator: String(asset.creator || ''),
      license: String(asset.licenseName || asset.license || ''),
      declared_use: 'own_or_licensed',
      credit: String(asset.attribution || asset.creator || ''),
      media_path: realFile,
      media_sha256: sha256,
      media_duration_us: Number(asset.durationUs || 0),
      media_width: Number(asset.width || 0),
      media_height: Number(asset.height || 0),
      media_fps_num: Number(asset.fpsNum || 0),
      media_fps_den: Number(asset.fpsDen || 1),
      passage_ids: passageIds,
      source_skill: String(asset.sourceSkill || asset.provider || ''),
      perceptual_hash: phash,
      ai_generated: Boolean(asset.aiGenerated),
      linked_clip_id: asset.linkedClipId || null,
    });

    if (passageIds.length > 0 && asset.recommendationRole !== 'alternative') {
      const linkedPassages = passageIds.map((id) => passageById.get(id)).filter(Boolean);
      let startUs = asset.startUs ?? linkedPassages[0]?.start_us ?? null;
      let endUs = asset.endUs ?? linkedPassages[linkedPassages.length - 1]?.end_us ?? null;
      if (Number.isInteger(startUs) && Number.isInteger(endUs) && endUs > startUs) {
        if (asset.kind !== 'video' && endUs - startUs > MAX_IMAGE_PLACEMENT_US) {
          warnings.push(`Placement image ${asset.id} plafonné à 6 s (zéro image fixe longue).`);
          endUs = startUs + MAX_IMAGE_PLACEMENT_US;
        }
        placements.push({
          placement_id: randomUUID(),
          candidate_id: candidateId,
          passage_ids: passageIds,
          start_us: startUs,
          end_us: endUs,
          source_in_us: Number(asset.sourceInUs || 0),
          auto_approve: Boolean(autoApprove),
        });
      }
    }
  }

  if (!candidates.length) {
    throw new Error('Aucun candidat valide produit depuis le manifeste.');
  }
  if (!candidates.some((c) => c.recommendation_role === 'recommended')) {
    candidates[0].recommendation_role = 'recommended';
  }

  const importRequest = {
    schema_version: 1,
    project_id: projectId,
    expected_revision: Number(expectedRevision),
    request_id: requestId,
    candidates,
    placements,
  };
  if (compositionId) {
    importRequest.composition_id = String(compositionId);
  }
  if (newChronology) {
    importRequest.new_chronology = true;
  }

  return {
    import_request: importRequest,
    warnings,
  };
}

const KEYLESS_PROVIDER_BY_SKILL = Object.freeze({
  search_wikimedia_archives: { provider: 'wikimedia', kind: 'image' },
  search_internet_archive: { provider: 'internet-archive', kind: 'video' },
  search_open_museums_science: { provider: 'nasa', kind: 'image' },
  search_svg_vectors_icons: { provider: 'iconify', kind: 'svg' },
});

function sanitizeFileSlug(value) {
  return (
    String(value || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/gu, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/gu, '-')
      .replace(/^-+|-+$/gu, '')
      .slice(0, 48) || 'asset'
  );
}

async function runWithConcurrency(items, concurrency, worker) {
  const results = new Array(items.length);
  let cursor = 0;
  const count = Math.max(1, Math.min(concurrency, items.length || 1));
  await Promise.all(
    Array.from({ length: count }, async () => {
      while (cursor < items.length) {
        const current = cursor;
        cursor += 1;
        results[current] = await worker(items[current], current);
      }
    }),
  );
  return results;
}

/**
 * Execute les recherches sans cle d'un plan de routage en concurrence bornee (4),
 * deduplique les candidats entre beats de l'acte, telecharge optionnellement
 * vers `medias/<folderId>/` et isole les beats necessitant CEF/Studio.
 */
export async function executeRoutingPlan(
  showDoc,
  {
    actId = null,
    folderId,
    limitPerBeat = 3,
    download = false,
    mediaRoot = getMediaRoot(),
    searchFn = searchArchiveMedia,
    fetchFn = fetch,
    concurrency = 4,
  } = {},
) {
  const cleanFolder = String(folderId || '').trim();
  if (!/^\d{8,}$/u.test(cleanFolder)) {
    throw new Error('--folder-id doit être un identifiant numérique d’au moins 8 chiffres.');
  }
  const safeLimit = Math.max(1, Math.min(20, Number(limitPerBeat) || 3));
  const plan = buildRoutingPlan(showDoc, { actId, folderId: cleanFolder });

  const keylessBeats = [];
  const pendingCefOrStudio = [];
  for (const beat of plan.beats) {
    const target = KEYLESS_PROVIDER_BY_SKILL[beat.skill];
    if (target) {
      keylessBeats.push({ beat, target });
    } else {
      pendingCefOrStudio.push({
        passage_id: beat.passage_id,
        act_id: beat.act_id,
        start_us: beat.start_us,
        end_us: beat.end_us,
        skill: beat.skill,
        target_medium: beat.target_medium,
        visual_role: beat.visual_role,
        visual_brief: beat.visual_brief,
        provider_commands: beat.provider_commands,
      });
    }
  }

  const searchResults = await runWithConcurrency(keylessBeats, concurrency, async ({ beat, target }) => {
    const query = String(beat.visual_brief || beat.text || '').replace(/\s+/gu, ' ').trim().slice(0, 140);
    if (!query) {
      return { beat, target, query, items: [], error: 'Requête vide pour ce beat.' };
    }
    try {
      const response = await searchFn({
        provider: target.provider,
        query,
        kind: target.kind,
        limit: safeLimit,
      });
      return {
        beat,
        target,
        query,
        items: Array.isArray(response?.items) ? response.items : [],
        error: null,
      };
    } catch (error) {
      return {
        beat,
        target,
        query,
        items: [],
        error: error instanceof Error ? error.message : String(error),
      };
    }
  });

  const usedKeys = new Set();
  const resolvedBeats = [];
  const manifestAssets = [];
  let downloadedAssets = 0;
  let failedQueries = 0;

  for (const entry of searchResults) {
    const { beat, target, query, items, error } = entry;
    if (error) {
      failedQueries += 1;
      resolvedBeats.push({
        passage_id: beat.passage_id,
        skill: beat.skill,
        provider: target.provider,
        query,
        status: 'error',
        error,
        candidates_count: 0,
        selected_asset_id: null,
        downloaded_path: null,
      });
      continue;
    }

    const picked = items.find((item) => {
      const dedupKey = String(item?.downloadUrl || item?.id || '').trim();
      return dedupKey && !usedKeys.has(dedupKey);
    }) || null;

    if (!picked) {
      resolvedBeats.push({
        passage_id: beat.passage_id,
        skill: beat.skill,
        provider: target.provider,
        query,
        status: items.length ? 'exhausted_duplicates' : 'no_match',
        error: null,
        candidates_count: items.length,
        selected_asset_id: null,
        downloaded_path: null,
      });
      continue;
    }

    const dedupKey = String(picked.downloadUrl || picked.id).trim();
    usedKeys.add(dedupKey);
    const assetEntry = {
      ...toManifestAsset(picked),
      passageIds: [beat.passage_id],
      recommendationRole: 'recommended',
    };
    let downloadedRelPath = null;
    let downloadError = null;

    if (download && picked.downloadUrl) {
      try {
        const res = await fetchFn(picked.downloadUrl, {
          signal: AbortSignal.timeout(30_000),
        });
        if (!res.ok) {
          throw new Error(`HTTP ${res.status} lors du téléchargement de ${picked.id}`);
        }
        let payload;
        let destSubdir;
        let ext;
        if (target.kind === 'svg') {
          const rawSvg = await res.text();
          const prepared = prepareSvgSource(rawSvg);
          payload = Buffer.from(`${prepared.svg}\n`, 'utf8');
          destSubdir = path.join('03_travail_scenes', 'assets_graphiques');
          ext = '.svg';
        } else if (target.kind === 'video' || picked.kind === 'video') {
          payload = Buffer.from(await res.arrayBuffer());
          destSubdir = path.join('01_sources', 'videos');
          ext = inferMediaExtension(picked) || '.mp4';
        } else {
          payload = Buffer.from(await res.arrayBuffer());
          destSubdir = path.join('01_sources', 'images');
          ext = inferMediaExtension(picked) || '.png';
        }
        const fileName = `${sanitizeFileSlug(beat.passage_id.slice(0, 8))}-${sanitizeFileSlug(picked.id)}${ext}`;
        const absDest = path.join(mediaRoot, cleanFolder, destSubdir, fileName);
        await mkdir(path.dirname(absDest), { recursive: true });
        await writeFile(absDest, payload);
        downloadedRelPath = `medias/${cleanFolder}/${path.join(destSubdir, fileName).replaceAll('\\', '/')}`;
        assetEntry.localPath = downloadedRelPath;
        assetEntry.sha256 = createHash('sha256').update(payload).digest('hex');
        assetEntry.bytes = payload.byteLength;
        downloadedAssets += 1;
      } catch (err) {
        downloadError = err instanceof Error ? err.message : String(err);
        failedQueries += 1;
      }
    }

    manifestAssets.push(assetEntry);
    resolvedBeats.push({
      passage_id: beat.passage_id,
      skill: beat.skill,
      provider: target.provider,
      query,
      status: downloadError ? 'download_error' : download ? 'downloaded' : 'matched',
      error: downloadError,
      candidates_count: items.length,
      selected_asset_id: assetEntry.id,
      downloaded_path: downloadedRelPath,
    });
  }

  return {
    schema_version: 1,
    format: 'track-content-visual-execution-v1',
    folder_id: cleanFolder,
    act_id: actId,
    summary: {
      total_beats: plan.beats.length,
      resolved_keyless_beats: resolvedBeats.filter((b) => b.status === 'downloaded' || b.status === 'matched').length,
      downloaded_assets: downloadedAssets,
      pending_cef_or_studio_count: pendingCefOrStudio.length,
      failed_queries: failedQueries,
    },
    resolved_beats: resolvedBeats,
    pending_cef_or_studio_beats: pendingCefOrStudio,
    acquisition_manifest: {
      format: 'track-content-media-acquisition-v1',
      schemaVersion: 1,
      assets: manifestAssets,
    },
  };
}

function parseCliArgs(argv) {
  const [subcommand, ...rest] = argv;
  const opts = {};
  for (let i = 0; i < rest.length; i += 1) {
    const key = rest[i];
    if (key === '--skip-phash' || key === '--auto-approve' || key === '--new-chronology' || key === '--download' || key === '--help') {
      opts[key.slice(2)] = true;
      continue;
    }
    if (!key.startsWith('--')) throw new Error(`Argument inattendu : ${key}`);
    const val = rest[++i];
    if (val === undefined) throw new Error(`Valeur manquante pour ${key}`);
    opts[key.slice(2)] = val;
  }
  return { subcommand, opts };
}

async function runCli() {
  const { subcommand, opts } = parseCliArgs(process.argv.slice(2));
  if (!subcommand || subcommand === '--help' || opts.help) {
    console.log(
      'Usage:\n' +
        '  node tools/script-visuals-orchestrator.mjs plan-route --show-json <show.json> [--folder-id <id>] [--act <act-id>] [--output <routing.json>]\n' +
        '  node tools/script-visuals-orchestrator.mjs execute-route --show-json <show.json> --folder-id <id> [--act <act-id>] [--limit <3>] [--download] [--output <execution.json>] [--manifest-out <acquisition.json>]\n' +
        '  node tools/script-visuals-orchestrator.mjs ingest-acquired --manifest <acq.json> --project-id <id> --folder-id <id> --expected-revision <rev> [--composition-id <id> | --new-chronology] [--show-json <show.json>] [--output <import.json>] [--skip-phash]',
    );
    return;
  }
  if (subcommand === 'plan-route') {
    if (!opts['show-json']) throw new Error('--show-json <show.json> requis pour plan-route.');
    const showDoc = JSON.parse(await readFile(path.resolve(REPO_ROOT, opts['show-json']), 'utf8'));
    const plan = buildRoutingPlan(showDoc, {
      actId: opts.act || null,
      folderId: opts['folder-id'] || '<folderId>',
    });
    const text = JSON.stringify(plan, null, 2) + '\n';
    if (opts.output) {
      const outPath = path.resolve(REPO_ROOT, opts.output);
      await mkdir(path.dirname(outPath), { recursive: true });
      await writeFile(outPath, text, 'utf8');
    }
    process.stdout.write(text);
    return;
  }
  if (subcommand === 'execute-route') {
    if (!opts['show-json'] || !opts['folder-id']) {
      throw new Error('--show-json <show.json> et --folder-id <id> sont obligatoires pour execute-route.');
    }
    const showDoc = JSON.parse(await readFile(path.resolve(REPO_ROOT, opts['show-json']), 'utf8'));
    const execution = await executeRoutingPlan(showDoc, {
      actId: opts.act || null,
      folderId: opts['folder-id'],
      limitPerBeat: opts.limit ? Number(opts.limit) : 3,
      download: Boolean(opts.download),
    });
    const text = JSON.stringify(execution, null, 2) + '\n';
    if (opts.output) {
      const outPath = path.resolve(REPO_ROOT, opts.output);
      await mkdir(path.dirname(outPath), { recursive: true });
      await writeFile(outPath, text, 'utf8');
    }
    if (opts['manifest-out']) {
      const manifestOutPath = path.resolve(REPO_ROOT, opts['manifest-out']);
      await mkdir(path.dirname(manifestOutPath), { recursive: true });
      await writeFile(manifestOutPath, JSON.stringify(execution.acquisition_manifest, null, 2) + '\n', 'utf8');
    }
    process.stdout.write(text);
    return;
  }
  if (subcommand === 'ingest-acquired') {
    if (!opts.manifest || !opts['project-id'] || !opts['folder-id'] || !opts['expected-revision']) {
      throw new Error('--manifest, --project-id, --folder-id et --expected-revision sont obligatoires.');
    }
    const manifestPath = path.resolve(REPO_ROOT, opts.manifest);
    const acquisitionManifest = JSON.parse(await readFile(manifestPath, 'utf8'));
    const showDoc = opts['show-json']
      ? JSON.parse(await readFile(path.resolve(REPO_ROOT, opts['show-json']), 'utf8'))
      : null;
    const mediaRoot = getMediaRoot();
    let phashMap = {};
    if (!opts['skip-phash']) {
      const imageFiles = [];
      for (const asset of acquisitionManifest.assets || []) {
        if (asset.kind !== 'video' && asset.usage !== 'reference_only') {
          try {
            imageFiles.push(await realpath(resolveAcquisitionFilePath(asset, opts['folder-id'], mediaRoot)));
          } catch {
            // Let buildImportFromAcquisition report file errors cleanly.
          }
        }
      }
      if (imageFiles.length) {
        try {
          phashMap = await runPhashPython(imageFiles);
        } catch {
          phashMap = {};
        }
      }
    }
    const result = await buildImportFromAcquisition({
      acquisitionManifest,
      showDoc,
      folderId: opts['folder-id'],
      projectId: opts['project-id'],
      expectedRevision: Number(opts['expected-revision']),
      compositionId: opts['composition-id'] || null,
      newChronology: Boolean(opts['new-chronology']),
      mediaRoot,
      phashMap,
      autoApprove: Boolean(opts['auto-approve']),
    });
    const text = JSON.stringify(result.import_request, null, 2) + '\n';
    if (opts.output) {
      const outPath = path.resolve(REPO_ROOT, opts.output);
      await mkdir(path.dirname(outPath), { recursive: true });
      await writeFile(outPath, text, 'utf8');
    }
    process.stdout.write(JSON.stringify({ ok: true, output: opts.output || null, warnings: result.warnings, counts: { candidates: result.import_request.candidates.length, placements: result.import_request.placements.length } }, null, 2) + '\n');
    return;
  }
  throw new Error(`Sous-commande inconnue : ${subcommand}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  runCli().catch((error) => {
    console.error(error?.message || String(error));
    process.exit(1);
  });
}
