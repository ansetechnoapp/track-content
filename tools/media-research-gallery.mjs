import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { readFile, realpath, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { confinedPath } from './media-research-core.mjs';
import { withResourceLease } from './resource-scheduler.mjs';
import { getMediaRoot } from './media-path-resolver.mjs';
import { resolvePrimaryWorktreeRoot } from './worktree-runtime.mjs';

const repo = fileURLToPath(new URL('../', import.meta.url));
const projectRoot = path.resolve(process.env.TRACK_CONTENT_PROJECT_ROOT || path.join(resolvePrimaryWorktreeRoot(repo), 'project'));
function resolveManifestInput(value) {
  const requested = path.isAbsolute(value) ? path.resolve(value) : path.resolve(repo, value);
  const inside = (parent, child) => {
    const relative = path.relative(path.resolve(parent), path.resolve(child));
    return relative === '' || (!relative.startsWith(`..${path.sep}`) && relative !== '..' && !path.isAbsolute(relative));
  };
  if (inside(repo, requested)) {
    const branchProjectRoot = path.join(repo, 'project');
    if (inside(branchProjectRoot, requested)) return path.join(projectRoot, path.relative(branchProjectRoot, requested));
    return requested;
  }
  if (inside(projectRoot, requested)) return requested;
  throw new Error('Le manifeste doit rester dans le worktree courant ou le dossier project/ canonique.');
}
const index = process.argv.indexOf('--manifest');
if (index < 0 || !process.argv[index + 1]) throw new Error('--manifest <recherche.json> requis.');
const manifest = await realpath(resolveManifestInput(process.argv[index + 1]));
const root = path.dirname(manifest);
const report = JSON.parse(await readFile(path.join(root, 'review/report.json'), 'utf8'));
const mediaRoot = getMediaRoot();
const projectMediaRoot = path.resolve(mediaRoot, String(report.localProjectId || ''));
const allowed = new Set(['review/gallery.html', 'review/report.json']);
for (const asset of report.assets) { allowed.add(asset.localPath); allowed.add(asset.preview); }
for (const transcript of report.transcripts || []) allowed.add(transcript.localPath);
if (report.youtubeTranscript) allowed.add(report.youtubeTranscript);
const mime = { '.html': 'text/html; charset=utf-8', '.json': 'application/json; charset=utf-8', '.txt': 'text/plain; charset=utf-8', '.srt': 'text/plain; charset=utf-8', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.png': 'image/png', '.mp4': 'video/mp4' };
function inside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === '' || (!relative.startsWith(`..${path.sep}`) && relative !== '..' && !path.isAbsolute(relative));
}
async function resolveGalleryFile(name) {
  if (!name.startsWith('hub/')) {
    const file = await realpath(confinedPath(root, name));
    confinedPath(root, file);
    return file;
  }
  if (!/^\d{8,}$/u.test(String(report.localProjectId || '')) || !inside(mediaRoot, projectMediaRoot)) throw new Error('Identité du hub absente du rapport.');
  const relative = name.slice('hub/'.length);
  const filePath = path.resolve(mediaRoot, relative);
  if (!inside(projectMediaRoot, filePath)) throw new Error('Fichier hors du dossier média du projet.');
  const file = await realpath(filePath);
  if (!inside(projectMediaRoot, file)) throw new Error('Le fichier sort du hub après résolution des liens.');
  return file;
}
const server = createServer(async (request, response) => {
  try {
    if (!['GET', 'HEAD'].includes(request.method)) { response.writeHead(405); response.end(); return; }
    const hostname = request.headers.host?.split(':')[0];
    if (!['127.0.0.1', 'localhost'].includes(hostname)) { response.writeHead(403); response.end(); return; }
    let name = decodeURIComponent(new URL(request.url, 'http://127.0.0.1').pathname).slice(1);
    if (!name) name = 'review/gallery.html';
    if (!allowed.has(name)) { response.writeHead(404); response.end(); return; }
    const file = await resolveGalleryFile(name);
    const size = (await stat(file)).size;
    let start = 0, end = size - 1;
    const range = request.headers.range;
    if (range) {
      const match = /^bytes=(\d+)-(\d*)$/.exec(range);
      if (!match || !Number.isSafeInteger(+match[1]) || +match[1] >= size || (match[2] && +match[2] < +match[1])) {
        response.writeHead(416, { 'Content-Range': 'bytes */' + size }); response.end(); return;
      }
      start = +match[1]; end = match[2] ? Math.min(+match[2], end) : end;
    }
    response.writeHead(range ? 206 : 200, {
      'Content-Type': mime[path.extname(file).toLowerCase()] || 'application/octet-stream',
      'Content-Length': end - start + 1,
      'Accept-Ranges': 'bytes',
      'Cache-Control': 'no-store',
      'X-Content-Type-Options': 'nosniff',
      'Content-Security-Policy': "default-src 'self'; style-src 'unsafe-inline'; media-src 'self'; img-src 'self'; frame-ancestors 'none'",
      ...(range ? { 'Content-Range': `bytes ${start}-${end}/${size}` } : {}),
    });
    if (request.method === 'HEAD') response.end();
    else createReadStream(file, { start, end }).on('error', () => response.destroy()).pipe(response);
  } catch { if (!response.headersSent) response.writeHead(404); response.end(); }
});
await withResourceLease({ profile: 'light', memoryMiB: 128, cpuThreads: 1, locks: ['media-research-gallery'] }, () => new Promise((resolve, reject) => {
  server.once('error', reject);
  server.once('close', resolve);
  const stop = () => { server.closeAllConnections(); server.close(); };
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  server.listen(3777, '127.0.0.1', () => console.log('Galerie B-roll : http://127.0.0.1:3777/'));
}));
