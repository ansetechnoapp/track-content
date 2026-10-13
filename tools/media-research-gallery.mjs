import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { readFile, realpath, stat } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { confinedPath } from './media-research-core.mjs';
import { withResourceLease } from './resource-scheduler.mjs';

const repo = fileURLToPath(new URL('../', import.meta.url));
const index = process.argv.indexOf('--manifest');
if (index < 0 || !process.argv[index + 1]) throw new Error('--manifest <recherche.json> requis.');
const manifest = await realpath(confinedPath(repo, process.argv[index + 1]));
confinedPath(repo, manifest);
const root = path.dirname(manifest);
const report = JSON.parse(await readFile(path.join(root, 'review/report.json'), 'utf8'));
const allowed = new Set(['review/gallery.html', 'review/report.json']);
for (const asset of report.assets) { allowed.add(asset.localPath); allowed.add(asset.preview); }
for (const transcript of report.transcripts || []) allowed.add(transcript.localPath);
if (report.youtubeTranscript) allowed.add(report.youtubeTranscript);
const mime = { '.html': 'text/html; charset=utf-8', '.json': 'application/json; charset=utf-8', '.txt': 'text/plain; charset=utf-8', '.srt': 'text/plain; charset=utf-8', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.png': 'image/png', '.mp4': 'video/mp4' };
const server = createServer(async (request, response) => {
  try {
    if (!['GET', 'HEAD'].includes(request.method)) { response.writeHead(405); response.end(); return; }
    const hostname = request.headers.host?.split(':')[0];
    if (!['127.0.0.1', 'localhost'].includes(hostname)) { response.writeHead(403); response.end(); return; }
    let name = decodeURIComponent(new URL(request.url, 'http://127.0.0.1').pathname).slice(1);
    if (!name) name = 'review/gallery.html';
    if (!allowed.has(name)) { response.writeHead(404); response.end(); return; }
    const file = await realpath(confinedPath(root, name));
    confinedPath(root, file);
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
