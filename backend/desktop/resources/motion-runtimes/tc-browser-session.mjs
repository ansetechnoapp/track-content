/**
 * Navigateur isolé partagé par les rendus Track Content (LiveScene et overlays d’export).
 * Node 22 sans dépendance : profil jetable, mode invité, pilotage CDP, sonde d’encodeur H.264.
 */
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

export const TEMP_PROFILE_PREFIX = 'tc-mc-cdp-';

export function getFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      const port = typeof addr === 'object' && addr ? addr.port : 0;
      srv.close(() => resolve(port));
    });
  });
}

export function detectBrowserExe(preferred) {
  const candidates = [
    preferred,
    process.env.TC_MOTION_BROWSER,
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
  ].filter(Boolean);
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  throw new Error('Aucun navigateur Chromium/Edge disponible pour le rendu Motion Craft.');
}

/** Mêmes réglages que `native_export/encoder_probe.rs` : un MP4 LiveScene peut ainsi être recopié tel quel. */
const H264_PROFILES = {
  h264_qsv: ['-profile:v', 'high', '-global_quality', '20', '-look_ahead', '0', '-bf', '0'],
  h264_mf: ['-profile:v', 'high', '-rate_control', 'quality', '-quality', '80', '-bf', '0'],
  libx264: ['-preset', 'medium', '-crf', '18', '-profile:v', 'high', '-bf', '0'],
  libopenh264: ['-b:v', '10M'],
};

function encoderArgs(codec, fps) {
  return [
    '-c:v', codec, ...H264_PROFILES[codec],
    '-g', String(Math.max(1, Math.round(fps * 2))),
    '-threads', '0',
    '-pix_fmt', 'yuv420p',
    '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv',
  ];
}

/** Encode réellement une image 64×64 : un encodeur listé par FFmpeg peut être absent de la machine. */
export function detectH264Encoder(ffmpegExe) {
  for (const codec of ['h264_qsv', 'h264_mf', 'libx264', 'libopenh264']) {
    const probe = spawnSync(ffmpegExe, [
      '-hide_banner', '-loglevel', 'error', '-f', 'lavfi', '-i', 'color=c=black:s=64x64:d=0.04',
      ...encoderArgs(codec, 30), '-f', 'null', '-',
    ], { stdio: 'ignore', windowsHide: true, timeout: 15000 });
    if (probe.status === 0) return { codec, args: (fps) => encoderArgs(codec, fps) };
  }
  throw new Error('Aucun encodeur H.264 utilisable dans ce FFmpeg (h264_qsv, h264_mf, libx264, libopenh264).');
}

/**
 * LS4-A.1 : Pré-initialise un profil Chromium/Edge strictement isolé pour empêcher
 * la connexion automatique au compte Microsoft (WAM / Implicit Sign-In) et toute
 * importation/synchronisation de cookies, favoris, saisies automatiques ou historique.
 */
export function seedIsolatedProfilePreferences(profileDir) {
  const defaultDir = path.join(profileDir, 'Default');
  fs.mkdirSync(defaultDir, { recursive: true });

  const preferences = {
    signin: {
      allowed: false,
      allowed_on_next_startup: false,
    },
    browser: {
      has_seen_welcome_page: true,
      signin: { allowed: false },
    },
    sync: {
      requested: false,
    },
    autofill: {
      profile_enabled: false,
      credit_card_enabled: false,
    },
    credentials_enable_service: false,
    profile: {
      password_manager_enabled: false,
    },
    edge: {
      implicit_signin_enabled: false,
      first_run_completed: true,
      show_hub_apps_tower: false,
    },
    edge_aad_signin: {
      enabled: false,
    },
  };
  fs.writeFileSync(
    path.join(defaultDir, 'Preferences'),
    JSON.stringify(preferences),
    'utf8'
  );

  const localState = {
    fre: { has_user_seen_fre: true },
    user_experience_metrics: { reporting_enabled: false },
    browser: { enabled_labs_experiments: [] },
  };
  fs.writeFileSync(
    path.join(profileDir, 'Local State'),
    JSON.stringify(localState),
    'utf8'
  );
}

/**
 * LS4-A.1 : Drapeaux anti-connexion, anti-synchro et sans bruit réseau pour Edge/Chrome headless.
 * Mesuré sur Edge 159 (LS4-B) : `msImplicitSignin` (cette casse exacte) empêche la connexion au compte Windows ;
 * `--guest` empêche l'import d'historique et de favoris, que `--incognito` laisse passer dans le profil Default.
 */
export function buildIsolatedBrowserArgs(port, profileDir, width, height, { webgl = false } = {}) {
  return [
    '--headless=new',
    '--guest',
    // Le compositeur WebGL 2 exige une carte graphique ou, à défaut, son émulation logicielle.
    ...(webgl ? ['--ignore-gpu-blocklist', '--enable-unsafe-swiftshader'] : ['--disable-gpu']),
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-sync',
    '--no-service-autorun',
    '--disable-background-networking',
    '--disable-component-update',
    '--disable-default-apps',
    '--disable-extensions',
    '--disable-client-side-phishing-detection',
    '--deny-permission-prompts',
    '--password-store=basic',
    '--use-mock-keychain',
    '--metrics-recording-only',
    '--disable-features=msImplicitSignin,msAccountConsistency,msEdgeAccountConsistency,EdgeAccountConsistency,msEdgeSignIn,msEdgeSync,SyncEnableHistoryDataType,OptimizationHints,WebAuthenticationAmbientSignin',
    '--hide-scrollbars',
    '--mute-audio',
    '--allow-file-access-from-files',
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${profileDir}`,
    `--window-size=${width},${height}`,
    'about:blank',
  ];
}

export async function waitForWsUrl(port, timeoutMs = 12000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/list`);
      if (res.ok) {
        const list = await res.json();
        const page = Array.isArray(list)
          ? list.find((t) => t.type === 'page' && t.webSocketDebuggerUrl)
          : null;
        if (page) return page.webSocketDebuggerUrl;
      }
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error('Délai dépassé en attendant le port CDP du navigateur headless.');
}

export async function terminateProcessTree(proc) {
  if (!proc || proc.exitCode !== null) return;
  const exitPromise = new Promise((resolve) => {
    proc.once('exit', () => resolve());
    proc.once('close', () => resolve());
  });
  try {
    proc.kill('SIGTERM');
  } catch {
    // ignore
  }
  await Promise.race([exitPromise, new Promise((r) => setTimeout(r, 700))]);
  if (proc.exitCode === null) {
    if (process.platform === 'win32' && proc.pid) {
      spawnSync('taskkill', ['/PID', String(proc.pid), '/T', '/F'], {
        stdio: 'ignore',
        windowsHide: true,
        timeout: 6000,
      });
    } else {
      try {
        proc.kill('SIGKILL');
      } catch {
        // ignore
      }
    }
    await Promise.race([exitPromise, new Promise((r) => setTimeout(r, 1200))]);
  }
}

export async function removeDirWithRetries(dirPath, attempts = 18) {
  for (let i = 0; i < attempts; i += 1) {
    try {
      fs.rmSync(dirPath, { recursive: true, force: true });
      if (!fs.existsSync(dirPath)) return true;
    } catch {
      // wait for Windows file handles to flush after msedge.exe tree exit
    }
    await new Promise((r) => setTimeout(r, Math.min(800, 120 * (i + 1))));
  }
  return !fs.existsSync(dirPath);
}

/**
 * LS4-A.1 : Nettoie opportunément d'anciens profils temporaires orphelins (> 30 min)
 * laissés par un crash antérieur, sans jamais toucher les rendus en cours.
 */
export function sweepStaleTempProfiles(excludeDir, maxAgeMs = 30 * 60 * 1000) {
  const tmpRoot = os.tmpdir();
  const now = Date.now();
  const excludedResolved = excludeDir ? path.resolve(excludeDir) : '';
  try {
    for (const entry of fs.readdirSync(tmpRoot, { withFileTypes: true })) {
      if (!entry.isDirectory() || !entry.name.startsWith(TEMP_PROFILE_PREFIX)) continue;
      const full = path.join(tmpRoot, entry.name);
      if (excludedResolved && path.resolve(full) === excludedResolved) continue;
      try {
        const st = fs.statSync(full);
        if (now - st.mtimeMs > maxAgeMs) {
          fs.rmSync(full, { recursive: true, force: true });
        }
      } catch {
        // Profil actif d'un autre rendu ou déjà supprimé : ignorer
      }
    }
  } catch {
    // ignore
  }
}

export class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.seq = 0;
    this.pending = new Map();
    this.listeners = new Map();
    this.ready = new Promise((resolve, reject) => {
      this.ws.addEventListener('open', () => resolve());
      this.ws.addEventListener('error', (err) => reject(err));
    });
    this.ws.addEventListener('message', (evt) => {
      let msg;
      try {
        msg = JSON.parse(String(evt.data));
      } catch {
        return;
      }
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) {
          reject(new Error(`CDP ${msg.error.code}: ${msg.error.message}`));
        } else {
          resolve(msg.result);
        }
      } else if (msg.method) {
        for (const fn of this.listeners.get(msg.method) || []) fn(msg.params || {});
      }
    });
  }

  onEvent(method, fn) {
    this.listeners.set(method, [...(this.listeners.get(method) || []), fn]);
  }

  async send(method, params = {}) {
    await this.ready;
    const id = ++this.seq;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP timeout on ${method}`));
      }, 20000);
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

  close() {
    try {
      this.ws.close();
    } catch {
      // ignore
    }
  }
}
