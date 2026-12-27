import { access, mkdir, readFile, realpath, stat, writeFile } from 'node:fs/promises';
import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runLocalCommand } from './local-process.mjs';
import { acquireAsset, confinedPath, normalizeMediaHubAsset, parseSrt, planCuts, resolveMediaHubAssetPath, sha256File, validateAsset, verifyMediaHubAssetPath } from './media-research-core.mjs';
import { ensureProjectMediaTree, getMediaRoot, getProjectMediaDir } from './media-path-resolver.mjs';
import { resolvePrimaryWorktreeRoot } from './worktree-runtime.mjs';
import { desktopRoot } from "./desktop-root.mjs";

const repo = fileURLToPath(new URL('../', import.meta.url));
const primaryRoot = resolvePrimaryWorktreeRoot(repo);
const projectRoot = path.resolve(process.env.TRACK_CONTENT_PROJECT_ROOT || path.join(primaryRoot, 'project'));
if (!path.isAbsolute(projectRoot) || path.basename(projectRoot).toLowerCase() !== 'project') throw new Error('TRACK_CONTENT_PROJECT_ROOT doit désigner le dossier project/ canonique.');
function inside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === '' || (!relative.startsWith(`..${path.sep}`) && relative !== '..' && !path.isAbsolute(relative));
}
function resolveManifestInput(value) {
  let requested = path.isAbsolute(value) ? path.resolve(value) : path.resolve(repo, value);
  if (inside(repo, requested)) {
    const branchProjectRoot = path.join(repo, 'project');
    if (inside(branchProjectRoot, requested)) return path.join(projectRoot, path.relative(branchProjectRoot, requested));
    return requested;
  }
  if (inside(projectRoot, requested)) return requested;
  throw new Error('Le manifeste doit rester dans le worktree courant ou le dossier project/ canonique.');
}

function slugify(value) {
  return String(value).normalize('NFD').replace(/[\u0300-\u036f]/gu, '').toLowerCase()
    .replace(/[^a-z0-9]+/gu, '-').replace(/^-+|-+$/gu, '').slice(0, 90) || 'asset';
}

function assetCategory(asset) {
  return asset.kind === 'video' ? '01_sources/b-roll' : '01_sources/images';
}

function assetPath(asset, folderId, root, mediaRoot) {
  const existingHubPath = resolveMediaHubAssetPath(asset, folderId, root, mediaRoot);
  if (existingHubPath) return existingHubPath;
  const extension = path.extname(asset.localPath || '').toLowerCase() || (asset.kind === 'video' ? '.mp4' : '.jpg');
  const prefix = asset.kind === 'video' ? 'SC00_BROLL' : 'GLOBAL_IMG';
  const fileName = `${prefix}_${slugify(asset.id)}_raw${extension}`;
  return path.join(getProjectMediaDir(folderId, assetCategory(asset)), fileName);
}

function updateAssetPath(asset, filePath, mediaRoot) {
  asset.mediaStorage = 'media-hub';
  asset.localPath = path.relative(mediaRoot, filePath).replaceAll('\\', '/');
}

async function writeManifest(filePath, manifest) {
  const temporary = `${filePath}.${process.pid}.${randomUUID()}.tmp`;
  await writeFile(temporary, `${JSON.stringify(manifest, null, 2)}\n`, { flag: 'wx' });
  const { rename, rm } = await import('node:fs/promises');
  try { await rename(temporary, filePath); }
  catch (error) { await rm(temporary, { force: true }).catch(() => {}); throw error; }
}

async function writeReceipt(asset, folderId, filePath, mediaRoot, receipt) {
  const directory = path.join(projectRoot, folderId, 'production', 'media', 'receipts');
  await mkdir(directory, { recursive: true });
  const body = {
    assetId: asset.id,
    sourceUrl: asset.sourceUrl,
    storage: 'media-hub',
    localPath: path.relative(mediaRoot, filePath).replaceAll('\\', '/'),
    ...receipt,
  };
  await writeFile(path.join(directory, `${asset.id}.receipt.json`), `${JSON.stringify(body, null, 2)}\n`, { flag: 'wx' });
}

function cryptoRandomId() {
  return randomUUID().slice(0, 8);
}

async function verifyMediaFile(filePath, folderId, mediaRoot, asset) {
  return verifyMediaHubAssetPath(filePath, folderId, mediaRoot, asset);
}

const args = process.argv.slice(2);
const argument = key => args[args.indexOf(key) + 1];
if (!args.includes('--manifest')) throw new Error('Utilisation : --manifest <recherche.json> [--acquire]');
const manifestPath = resolveManifestInput(argument('--manifest'));
const realManifest = await realpath(manifestPath);
if (!inside(projectRoot, realManifest) && !inside(repo, realManifest)) throw new Error('Le manifeste sort des dossiers autorisés après résolution des chemins.');
const root = path.dirname(realManifest);
const manifest = JSON.parse(await readFile(realManifest, 'utf8'));
const inferredProjectId = path.relative(projectRoot, realManifest).split(path.sep)[0];
const localProjectId = argument('--local-project-id') || (/^\d{8,}$/u.test(inferredProjectId) ? inferredProjectId : '');
if (!/^\d{8,}$/u.test(localProjectId)) throw new Error('--local-project-id <folderId> est requis lorsque le manifeste n’est pas dans project/<folderId>/.');
const projectDirectory = path.join(projectRoot, localProjectId);
const info = await readFile(path.join(projectDirectory, 'Info.md'), 'utf8');
if (!new RegExp("^- Identifiant local du dossier\\s*:\\s*`" + localProjectId + "`", 'mu').test(info)) throw new Error('Info.md ne confirme pas le dossier-projet indiqué.');
manifest.localProjectId = localProjectId;
manifest.mediaStorage = 'media-hub';
const mediaRoot = getMediaRoot();
const acquire = args.includes('--acquire') || (args.includes('--mode') && argument('--mode') === 'acquire');
const acquireOnly = args.includes('--acquire-only');
if (args.includes('--mode') && !['review', 'acquire'].includes(argument('--mode'))) throw new Error('Mode review ou acquire requis.');
if (acquireOnly && !acquire) throw new Error('--acquire-only exige aussi --acquire.');
if (manifest.format !== 'track-content-media-acquisition-v1' || manifest.schemaVersion !== 1 || !Array.isArray(manifest.assets) || manifest.assets.length > 100) throw new Error('Manifeste acquisition v1 requis, 100 médias maximum.');
const ids = new Set();
// Validate every entry before any acquisition or output.
for (const asset of manifest.assets) {
  Object.assign(asset, normalizeMediaHubAsset(asset, localProjectId));
  validateAsset(asset, root, { mediaRoot });
  if (ids.has(asset.id)) throw new Error('Identifiant média dupliqué.');
  ids.add(asset.id);
}
await ensureProjectMediaTree(localProjectId);
if (acquireOnly) {
  const acquired = [];
  for (const asset of manifest.assets) {
    validateAsset(asset, root, { mediaRoot });
    const local = assetPath(asset, localProjectId, root, mediaRoot);
    let receipt = null;
    try { await access(local); }
    catch (error) {
      if (error.code !== 'ENOENT') throw error;
      await mkdir(path.dirname(local), { recursive: true });
      receipt = await acquireAsset(asset, local);
      await writeReceipt(asset, localProjectId, local, mediaRoot, receipt);
    }
    await verifyMediaFile(local, localProjectId, mediaRoot, asset);
    const digest = await sha256File(local);
    if (asset.sha256 && asset.sha256 !== digest) throw new Error('Empreinte différente : ' + asset.id);
    updateAssetPath(asset, local, mediaRoot);
    acquired.push({ id: asset.id, localPath: asset.localPath, storage: 'media-hub', bytes: (await stat(local)).size, sha256: digest, ...(receipt || {}) });
  }
  await writeManifest(realManifest, manifest);
  console.log(JSON.stringify({ acquisitionOnly: true, manifest: path.relative(repo, realManifest).replaceAll('\\', '/'), assets: acquired }));
  process.exit(0);
}
const runtime = path.join(desktopRoot(repo), 'runtime');
const ffprobe = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || path.join(runtime, 'ffprobe.exe');
const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || path.join(runtime, 'ffmpeg.exe');
await Promise.all([access(ffprobe), access(ffmpeg)]);
const output = path.join(root, 'review');
await mkdir(output, { recursive: true });
const reviewed = [];
for (const asset of manifest.assets) {
  validateAsset(asset, root, { mediaRoot });
  const local = assetPath(asset, localProjectId, root, mediaRoot);
  let receipt = null;
  try { await access(local); }
  catch (error) {
    if (error.code !== 'ENOENT' || !acquire) throw error;
    await mkdir(path.dirname(local), { recursive: true });
    receipt = await acquireAsset(asset, local);
    await writeReceipt(asset, localProjectId, local, mediaRoot, receipt);
  }
  await verifyMediaFile(local, localProjectId, mediaRoot, asset);
  const digest = await sha256File(local);
  if (asset.sha256 && asset.sha256 !== digest) throw new Error('Empreinte différente : ' + asset.id);
  const probe = await runLocalCommand(ffprobe, ['-v', 'error', '-show_entries', 'format=duration:stream=codec_type,codec_name,width,height,avg_frame_rate', '-of', 'json', local], { timeoutMs: 15000 });
  if (probe.code) throw new Error(probe.stderr);
  const metadata = JSON.parse(probe.stdout);
  if (!metadata.streams?.some(stream => stream.codec_type === 'video')) throw new Error('Aucune image décodable : ' + asset.id);
  const preview = path.join(getProjectMediaDir(localProjectId, '04_rendus/previews_360p'), `REVUE_IMG_media-research-${slugify(asset.id)}-${cryptoRandomId()}_360p.jpg`);
  const snapshot = await runLocalCommand(ffmpeg, ['-hide_banner', '-y', ...(asset.kind === 'video' ? ['-ss', '0'] : []), '-threads', '0', '-i', local, '-frames:v', '1', '-vf', 'scale=640:-2', '-threads', '0', preview], { timeoutMs: 30000, resources: { profile: 'render', memoryMiB: 512, cpuThreads: 2, locks: ['heavy-render'] } });
  if (snapshot.code) throw new Error(snapshot.stderr);
  updateAssetPath(asset, local, mediaRoot);
  reviewed.push({ ...asset, ...receipt, mediaStorage: 'media-hub', localPath: `hub/${asset.localPath}`, bytes: (await stat(local)).size, sha256: digest, probe: metadata, preview: `hub/${path.relative(mediaRoot, preview).replaceAll('\\', '/')}` });
}
await writeManifest(realManifest, manifest);
const transcriptResults = [];
for (const transcript of manifest.transcripts || []) {
  const source = confinedPath(root, transcript.localPath);
  confinedPath(root, await realpath(source));
  const cues = parseSrt(await readFile(source, 'utf8'));
  const result = { ...transcript, sha256: await sha256File(source), cueCount: cues.length, cues, cuts: transcript.query ? planCuts(cues, transcript.query, transcript.handles || {}) : [] };
  transcriptResults.push(result);
}
const report = { ...manifest, reviewedAt: new Date().toISOString(), assets: reviewed, transcripts: transcriptResults };
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2));
const escape = value => String(value).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const timecode = value => { const ms = Math.round(value); return [Math.floor(ms / 3600000), Math.floor(ms / 60000) % 60, Math.floor(ms / 1000) % 60].map(v => String(v).padStart(2, '0')).join(':') + ',' + String(ms % 1000).padStart(3, '0'); };
const cards = reviewed.map(asset => `<article><h2>${escape(asset.title)}</h2>${asset.kind === 'video' ? `<video controls preload="metadata" poster="/${escape(asset.preview)}" src="/${escape(asset.localPath)}"></video>` : `<img alt="${escape(asset.title)}" src="/${escape(asset.localPath)}">`}<p>${escape(asset.creator)} · ${escape(asset.licenseName)}<br>${asset.usage === 'reference_only' ? 'Référence personnelle — droits de publication non établis' : 'Candidat de production — vérifier les conditions pour le montage choisi'}</p>${asset.licenseVerificationBasis ? `<p>${escape(asset.licenseVerificationBasis)}</p>` : ''}${asset.attribution ? `<p>${escape(asset.attribution)}</p>` : ''}${asset.provider === 'blender' ? '<p>Extrait de Sintel — Blender Foundation / équipe Durian, CC BY 3.0. Coupe et réduction à 960 px. Conserver le générique demandé par l’auteur avant publication.</p>' : ''}<a href="/${escape(asset.localPath)}" download>Télécharger le fichier</a> · <a href="${escape(asset.sourceUrl)}" target="_blank" rel="noreferrer">Source</a> · <a href="${escape(asset.licenseUrl)}" target="_blank" rel="noreferrer">Licence</a></article>`).join('');
const transcripts = transcriptResults.map(t => `<article><h2>${escape(t.title)}</h2><p>${t.cueCount} segments · ${t.timecodeBasis === 'full_author_movie' ? 'timecodes du film complet' : 'timecodes du clip téléchargé'}</p><a href="/${escape(t.localPath)}" download>Télécharger le SRT</a>${t.cuts.map(cut => `<p><strong>${escape(cut.text)}</strong><br>Coupe : ${timecode(cut.startMs)} → ${timecode(cut.endMs)}<br>À écouter et à revoir avant montage.</p>`).join('')}${t.timingNote ? '<p>Écart constaté : le SRT Clip.Cafe est décalé de 0,5 s par rapport à la page. Vérifier l’alignement sonore.</p>' : ''}</article>`).join('');
const html = `<!doctype html><html lang="fr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Tests B-roll — Track Content</title><style>body{margin:0;background:#10191a;color:#eef4ef;font:16px system-ui;padding:28px}main{max-width:1200px;margin:auto}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(290px,1fr));gap:20px}article{padding:20px;background:#20312b;border-radius:16px}h2{font-size:20px}video,img{width:100%;height:250px;object-fit:contain;background:#000;border-radius:8px}a{color:#b8edb6}pre{white-space:pre-wrap;overflow-wrap:anywhere}p{line-height:1.5}</style><main><h1>Tests réels de recherche B-roll</h1><p>${escape(manifest.topic)} · sources, fichiers contrôlés et coupes proposées</p><p><a href="/review/report.json" download>Télécharger le manifeste et les contrôles</a>${manifest.youtubeTranscript ? ` · <a href="/${escape(manifest.youtubeTranscript)}" download>Transcription YouTube timecodée</a>` : ''}</p><section class="grid">${cards}${transcripts}</section></main></html>`;
await writeFile(path.join(output, 'gallery.html'), html);
console.log(JSON.stringify({ report: path.join(output, 'report.json'), gallery: path.join(output, 'gallery.html'), assets: reviewed.length, transcriptFiles: transcriptResults.length }));
