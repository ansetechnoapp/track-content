import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const BROWSER_CANDIDATES = [
  path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Microsoft', 'Edge', 'Application', 'msedge.exe'),
  path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Microsoft', 'Edge', 'Application', 'msedge.exe'),
  path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Google', 'Chrome', 'Application', 'chrome.exe'),
  path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Google', 'Chrome', 'Application', 'chrome.exe'),
];

export function findBrowserExecutable(overridePath) {
  const chosen = overridePath || process.env.TC_CAPTURE_BROWSER;
  if (chosen) {
    if (!fs.existsSync(chosen)) {
      throw new Error(`Navigateur introuvable : ${chosen}`);
    }
    return chosen;
  }
  for (const candidate of BROWSER_CANDIDATES) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error('Aucun navigateur Chromium/Edge trouvé (msedge.exe ou chrome.exe requis).');
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export class CdpSession {
  constructor(wsUrl) {
    this.wsUrl = wsUrl;
    this.ws = null;
    this.nextId = 1;
    this.pending = new Map();
    this.listeners = new Map();
  }

  /** Abonne un gestionnaire à un événement CDP (ex. `Runtime.exceptionThrown`). */
  on(method, handler) {
    const handlers = this.listeners.get(method) || [];
    handlers.push(handler);
    this.listeners.set(method, handlers);
  }

  async connect() {
    await new Promise((resolve, reject) => {
      const ws = new WebSocket(this.wsUrl);
      this.ws = ws;
      ws.addEventListener('open', () => resolve(), { once: true });
      ws.addEventListener('error', (err) => reject(new Error(`CDP WebSocket error: ${err?.message || 'failed'}`)), { once: true });
      ws.addEventListener('message', (event) => {
        let msg;
        try {
          msg = JSON.parse(String(event.data));
        } catch {
          return;
        }
        if (msg.method) {
          for (const handler of this.listeners.get(msg.method) || []) handler(msg.params ?? {});
          return;
        }
        if (msg.id && this.pending.has(msg.id)) {
          const { resolve: res, reject: rej } = this.pending.get(msg.id);
          this.pending.delete(msg.id);
          if (msg.error) {
            rej(new Error(`CDP ${msg.error.code ?? ''}: ${msg.error.message || JSON.stringify(msg.error)}`));
          } else {
            res(msg.result ?? {});
          }
        }
      });
      ws.addEventListener('close', () => {
        for (const [, entry] of this.pending) {
          entry.reject(new Error('CDP WebSocket fermé.'));
        }
        this.pending.clear();
      });
    });
  }

  send(method, params = {}, timeoutMs = 30_000) {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      return Promise.reject(new Error('Session CDP non connectée.'));
    }
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (this.pending.has(id)) {
          this.pending.delete(id);
          reject(new Error(`Timeout CDP (${timeoutMs} ms) sur ${method}`));
        }
      }, timeoutMs);
      this.pending.set(id, {
        resolve: (val) => {
          clearTimeout(timer);
          resolve(val);
        },
        reject: (err) => {
          clearTimeout(timer);
          reject(err);
        },
      });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  async evaluate(expression, awaitPromise = true) {
    const res = await this.send('Runtime.evaluate', {
      expression,
      awaitPromise,
      returnByValue: true,
    });
    if (res.exceptionDetails) {
      const text =
        res.exceptionDetails.exception?.description ||
        res.exceptionDetails.text ||
        'Erreur JS dans Runtime.evaluate';
      throw new Error(text);
    }
    return res.result?.value;
  }

  async setViewport(width, height, deviceScaleFactor = 1) {
    await this.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor,
      mobile: false,
    });
  }

  async capturePng({ clip } = {}) {
    const params = { format: 'png', fromSurface: true };
    if (clip) {
      params.clip = {
        x: Math.max(0, Number(clip.x) || 0),
        y: Math.max(0, Number(clip.y) || 0),
        width: Math.max(1, Number(clip.width) || 1),
        height: Math.max(1, Number(clip.height) || 1),
        scale: Number(clip.scale) || 1,
      };
    }
    const res = await this.send('Page.captureScreenshot', params, 30_000);
    return Buffer.from(res.data, 'base64');
  }

  close() {
    try {
      this.ws?.close();
    } catch {
      // ignore
    }
    this.ws = null;
  }
}

/** Sans `--guest` ET `msImplicitSignin`, un profil Edge neuf se connecte au compte Windows et importe ses données. */
const ACCOUNT_FEATURES = [
  'msImplicitSignin', 'msAccountConsistency', 'msEdgeAccountConsistency', 'EdgeAccountConsistency',
  'msEdgeSignIn', 'msEdgeSync', 'SyncEnableHistoryDataType', 'WebAuthenticationAmbientSignin',
];

export async function launchHeadlessBrowser({ browserPath, width = 1360, height = 860, disableFeatures = [] } = {}) {
  const exe = findBrowserExecutable(browserPath);
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tc-ui-v2-capture-'));

  const args = [
    '--headless=new',
    '--guest',
    `--disable-features=${[...ACCOUNT_FEATURES, ...disableFeatures].join(',')}`,
    '--disable-gpu-sandbox',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-extensions',
    '--disable-background-networking',
    '--disable-sync',
    '--metrics-recording-only',
    '--mute-audio',
    '--hide-scrollbars',
    `--window-size=${width},${height}`,
    '--remote-debugging-port=0',
    `--user-data-dir=${profileDir}`,
    'about:blank',
  ];

  const child = spawn(exe, args, {
    stdio: ['ignore', 'pipe', 'pipe'],
    windowsHide: true,
  });

  let stderrBuf = '';
  let debugPort = null;

  await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      reject(new Error(`Délai dépassé au démarrage du navigateur headless.\n${stderrBuf}`));
    }, 20_000);

    const onData = (chunk) => {
      stderrBuf += chunk.toString('utf8');
      const match = stderrBuf.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//i);
      if (match) {
        debugPort = Number(match[1]);
        clearTimeout(timeout);
        resolve();
      }
    };
    child.stderr.on('data', onData);
    child.stdout.on('data', onData);
    child.once('exit', (code) => {
      if (!debugPort) {
        clearTimeout(timeout);
        reject(new Error(`Navigateur headless arrêté prématurément (code ${code}).\n${stderrBuf}`));
      }
    });
  });

  let pageTarget = null;
  for (let i = 0; i < 40; i++) {
    const res = await fetch(`http://127.0.0.1:${debugPort}/json/list`);
    const list = await res.json();
    pageTarget = list.find((t) => t.type === 'page' && t.webSocketDebuggerUrl);
    if (pageTarget) break;
    await sleep(100);
  }
  if (!pageTarget) {
    child.kill();
    throw new Error('Aucune cible page CDP trouvée.');
  }

  const cdp = new CdpSession(pageTarget.webSocketDebuggerUrl);
  await cdp.connect();
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.setViewport(width, height, 1);

  return {
    cdp,
    browserExe: exe,
    debugPort,
    async close() {
      cdp.close();
      try {
        child.kill();
      } catch {
        // ignore
      }
      await sleep(250);
      try {
        fs.rmSync(profileDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
      } catch {
        // ignore
      }
    },
  };
}
