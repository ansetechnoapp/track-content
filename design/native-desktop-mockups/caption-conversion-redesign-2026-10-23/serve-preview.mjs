import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const allowed = new Map([
  ['/mockup-preview.html', ['mockup-preview.html', 'text/html; charset=utf-8']],
  ['/before-panel-closed-live.png', ['before-panel-closed-live.png', 'image/png']],
  ['/before-panel-open-live.png', ['before-panel-open-live.png', 'image/png']],
]);

createServer(async (request, response) => {
  const pathname = new URL(request.url ?? '/', 'http://127.0.0.1').pathname;
  const entry = allowed.get(pathname);
  if (!entry) {
    response.writeHead(404);
    response.end('Not found');
    return;
  }
  try {
    const body = await readFile(path.join(root, entry[0]));
    response.writeHead(200, { 'Content-Type': entry[1], 'Cache-Control': 'no-store' });
    response.end(body);
  } catch {
    response.writeHead(500);
    response.end('Preview asset unavailable');
  }
}).listen(4373, '127.0.0.1');
