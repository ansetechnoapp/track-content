import { spawn } from 'node:child_process';
import { mkdtemp, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const chrome = 'C:/Program Files/Google/Chrome/Application/chrome.exe';
const folder = path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1'));
const pageUrl = pathToFileURL(path.join(folder, 'proposition.html')).href;
const states = [
  { width: 1280, panel: 'open', file: 'proposition-1280x820.png' },
  { width: 1280, panel: 'closed', file: 'proposition-1280x820-panneau-ferme.png' },
  { width: 1510, panel: 'open', file: 'proposition-1510x820.png' },
];
const profile = await mkdtemp(path.join(tmpdir(), 'tc-mockup-'));
const child = spawn(chrome, [
  '--headless=new', '--remote-debugging-port=9334', `--user-data-dir=${profile}`,
  '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--force-device-scale-factor=1',
  'about:blank',
], { stdio: 'ignore' });

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let targets;
for (let attempt = 0; attempt < 50; attempt++) {
  try {
    targets = await (await fetch('http://127.0.0.1:9334/json/list')).json();
    if (targets.length) break;
  } catch {}
  await sleep(200);
}
if (!targets?.length) { child.kill(); throw new Error('Chrome CDP unavailable.'); }
const page = targets.find((target) => target.type === 'page');
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { socket.addEventListener('open', resolve, { once: true }); socket.addEventListener('error', reject, { once: true }); });
let nextId = 0;
const pending = new Map();
socket.addEventListener('message', (event) => {
  const message = JSON.parse(event.data);
  const entry = pending.get(message.id);
  if (!entry) return;
  pending.delete(message.id);
  if (message.error) entry.reject(new Error(message.error.message)); else entry.resolve(message.result);
});
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++nextId;
  pending.set(id, { resolve, reject });
  socket.send(JSON.stringify({ id, method, params }));
});

await send('Page.enable');
await send('Runtime.enable');
for (const state of states) {
  await send('Emulation.setDeviceMetricsOverride', { width: state.width, height: 872, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: `${pageUrl}?w=${state.width}&panel=${state.panel}` });
  for (let attempt = 0; attempt < 40; attempt++) {
    await sleep(250);
    const ready = await send('Runtime.evaluate', {
      returnByValue: true,
      expression: `(() => { const img = document.querySelector('.page img'); return Boolean(img && img.complete && img.naturalWidth > 0) && document.getElementById('state-line').textContent.length > 0; })()`,
    });
    if (ready.result.value === true) break;
  }
  await sleep(400);
  const metrics = await send('Runtime.evaluate', {
    returnByValue: true,
    expression: `JSON.stringify({ vw: innerWidth, vh: innerHeight, sw: document.documentElement.scrollWidth, window: document.querySelector('.window').getBoundingClientRect().width, projects: document.querySelector('.projects')?.getBoundingClientRect().width ?? 0, center: document.querySelector('.studio').getBoundingClientRect().width, dock: document.querySelector('.dock').getBoundingClientRect().width, page: document.querySelector('.page').getBoundingClientRect().height, src: document.querySelector('.page img').getAttribute('src') })`,
  });
  const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  await writeFile(path.join(folder, state.file), Buffer.from(shot.data, 'base64'));
  console.log(`${state.width}x820 ${state.panel} ${metrics.result.value}`);
}
socket.close();
child.kill();
