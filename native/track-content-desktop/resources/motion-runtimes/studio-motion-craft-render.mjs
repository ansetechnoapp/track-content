#!/usr/bin/env node
/**
 * Track Content — Native Motion Craft 30 fps Renderer + Blocking DomPreRenderAudit
 * (Lots MC1 + MC2 + MC3 + LS4-A + LS4-A.1 Edge Isolation + LS4-B sourceInSec).
 * Zero external dependencies: Node 22 built-ins + isolated headless Edge/Chrome CDP + embedded ffmpeg.exe.
 * Mode images fixes : --single-frame-sec <s> --out-png <fichier>, ou --single-frames-json '[{"sec":1,"outPng":"…"}]'
 * (liste vide = seulement la liste des éléments). Ni FFmpeg ni audit de mise en page.
 * Exit codes: 0 = rendered, 1 = engine failure, 2 = DOM audit refused, 3 = scene script error.
 */
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { spawn, spawnSync } from 'node:child_process';

const TEMP_PROFILE_PREFIX = 'tc-mc-cdp-';

const ARG_KEYS = {
  '--job': 'job',
  '--single-frame-sec': 'singleFrameSec',
  '--out-png': 'outPng',
  '--single-frames-json': 'singleFramesJson',
};

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    const key = ARG_KEYS[a];
    if (key && i + 1 < argv.length) {
      out[key] = argv[i + 1];
      i += 1;
    }
  }
  return out;
}

/** Images fixes demandées, ou null pour un rendu vidéo complet. */
function parseSingleFrames(args) {
  let frames = null;
  if (args.singleFramesJson !== undefined) {
    frames = JSON.parse(args.singleFramesJson);
  } else if (args.singleFrameSec !== undefined || args.outPng !== undefined) {
    frames = [{ sec: Number(args.singleFrameSec), outPng: args.outPng }];
  }
  if (frames === null) return null;
  const valid = Array.isArray(frames)
    && frames.every((f) => Number.isFinite(f?.sec) && f.sec >= 0 && typeof f.outPng === 'string' && f.outPng);
  if (!valid) throw new Error('Images fixes invalides : chaque entrée exige sec (≥ 0) et outPng.');
  return frames;
}

function getFreePort() {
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

function detectBrowserExe(preferred) {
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

function detectH264Codec(ffmpegExe) {
  const probe = spawnSync(ffmpegExe, ['-hide_banner', '-encoders'], {
    encoding: 'utf8',
    windowsHide: true,
    timeout: 8000,
  });
  const text = `${probe.stdout || ''}\n${probe.stderr || ''}`;
  for (const codec of ['libopenh264', 'h264_mf', 'libx264']) {
    if (text.includes(codec)) return codec;
  }
  return 'libopenh264';
}

/**
 * LS4-A.1 : Pré-initialise un profil Chromium/Edge strictement isolé pour empêcher
 * la connexion automatique au compte Microsoft (WAM / Implicit Sign-In) et toute
 * importation/synchronisation de cookies, favoris, saisies automatiques ou historique.
 */
function seedIsolatedProfilePreferences(profileDir) {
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
function buildIsolatedBrowserArgs(port, profileDir, width, height) {
  return [
    '--headless=new',
    '--guest',
    '--disable-gpu',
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

async function waitForWsUrl(port, timeoutMs = 12000) {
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

async function terminateProcessTree(proc) {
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

async function removeDirWithRetries(dirPath, attempts = 18) {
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
function sweepStaleTempProfiles(excludeDir, maxAgeMs = 30 * 60 * 1000) {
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

class CdpClient {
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

async function waitForAssetsLoaded(cdp, timeoutMs = 4000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    const res = await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        const imgs = Array.from(document.querySelectorAll('img'));
        const pendingImg = imgs.some((img) => img.getAttribute('src') && !img.complete);
        const vids = Array.from(document.querySelectorAll('video'));
        const pendingVid = vids.some((v) => v.getAttribute('src') && v.readyState < 2 && !v.error);
        return !pendingImg && !pendingVid;
      })()`,
      returnByValue: true,
    });
    if (res?.result?.value === true) return;
    await new Promise((r) => setTimeout(r, 80));
  }
}

function describeCdpException(details) {
  const thrown = details?.exception;
  const text = String(thrown?.description ?? thrown?.value ?? details?.text ?? 'Exception JavaScript');
  return { stage: 'runtime_exception', message: text.split('\n')[0], stack: text.slice(0, 600) };
}

// Erreurs notées par la page (window.__tcErrors) + exceptions vues par CDP, sans doublon.
async function collectScriptErrors(cdp, cdpExceptions) {
  const res = await cdp.send('Runtime.evaluate', {
    expression: 'Array.isArray(window.__tcErrors) ? window.__tcErrors : []',
    returnByValue: true,
  });
  const pageErrors = Array.isArray(res?.result?.value) ? res.result.value : [];
  const unseen = cdpExceptions.filter((ex) => !pageErrors.some((e) => ex.message.includes(e.message)));
  return [...pageErrors, ...unseen];
}

function reportScriptErrors(scriptErrors) {
  console.log(JSON.stringify({ ok: false, stage: 'custom_html_script_error', errors: scriptErrors }));
  process.exitCode = 3;
}

/** Éléments éditables réellement présents, pour rattacher les retouches humaines après une régénération. */
async function collectDomElements(cdp) {
  const res = await cdp.send('Runtime.evaluate', {
    expression: `(() => {
      const seen = new Set();
      const out = [];
      for (const el of document.querySelectorAll('[data-tc-id]:not([data-tc-added="1"])')) {
        const id = el.getAttribute('data-tc-id');
        if (!id || seen.has(id)) continue;
        seen.add(id);
        out.push({
          id,
          kind: el.getAttribute('data-tc-kind') || el.tagName.toLowerCase(),
          label: el.getAttribute('data-tc-label') || '',
          text: (el.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 240),
        });
        if (out.length >= 500) break;
      }
      return out;
    })()`,
    returnByValue: true,
  });
  return Array.isArray(res?.result?.value) ? res.result.value : [];
}

/** Capture quelques instants de la scène, sans vidéo : environ une demi-seconde par image. */
async function captureSingleFrames(cdp, frames) {
  for (const frame of frames) {
    await cdp.send('Runtime.evaluate', {
      expression: `window.__tcSeek(${frame.sec.toFixed(6)}); true;`,
      returnByValue: true,
    });
    const shot = await cdp.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    fs.mkdirSync(path.dirname(path.resolve(frame.outPng)), { recursive: true });
    fs.writeFileSync(frame.outPng, Buffer.from(shot.data, 'base64'));
  }
}

// Scène libre livrée comme une boîte noire : l'humain ne pourrait rien y retoucher.
const EDITABILITY_CODES = new Set(['DUPLICATE_TC_ID', 'UNEDITABLE_CUSTOM_HTML']);

/**
 * Audit « zéro boîte noire » d'une scène custom_html. Les blocs nommés d'office par le runtime
 * (data-tc-auto) et les éléments ajoutés à la main ne comptent pas comme balisage de l'auteur.
 */
async function auditEditability(cdp, auditTimesSec, width, height) {
  const issues = new Map();
  for (const t of auditTimesSec) {
    const res = await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        window.__tcSeek(${Number(t).toFixed(4)});
        const stage = document.getElementById('stage');
        const stageArea = ${width} * ${height};
        const authored = '[data-tc-id]:not([data-tc-auto="1"]):not([data-tc-added="1"])';
        const nodes = Array.from(stage.querySelectorAll(authored));
        const found = [];
        const counts = new Map();
        nodes.forEach((el) => {
          const id = el.getAttribute('data-tc-id');
          counts.set(id, (counts.get(id) || 0) + 1);
        });
        counts.forEach((n, id) => {
          if (n > 1) found.push({ code: 'DUPLICATE_TC_ID', box: id, detail: 'data-tc-id "' + id + '" présent ' + n + ' fois' });
        });
        if (nodes.length === 0) {
          found.push({ code: 'UNEDITABLE_CUSTOM_HTML', box: 'stage', detail: 'Aucun élément [data-tc-id] : ajoute-en un sur chaque texte, carte et image' });
          return found;
        }
        const area = (el) => { const r = el.getBoundingClientRect(); return Math.max(0, r.width) * Math.max(0, r.height); };
        const opacity = (el) => {
          let value = 1;
          for (let n = el; n && n !== document.documentElement; n = n.parentElement) {
            const cs = getComputedStyle(n);
            if (cs.display === 'none' || cs.visibility === 'hidden') return 0;
            value *= parseFloat(cs.opacity || '1');
          }
          return value;
        };
        const hasOwnText = (el) => Array.from(el.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim());
        const all = Array.from(stage.querySelectorAll('*')).filter((el) => !['STYLE', 'SCRIPT', 'BR'].includes(el.tagName));
        const isBlock = (el) => {
          if (el instanceof SVGElement && el.tagName !== 'svg') return false;
          if (hasOwnText(el) || ['IMG', 'VIDEO', 'svg'].includes(el.tagName)) return true;
          const cs = getComputedStyle(el);
          return cs.backgroundImage !== 'none' || parseFloat(cs.borderTopWidth) > 0
            || !['rgba(0, 0, 0, 0)', 'transparent'].includes(cs.backgroundColor);
        };
        if (nodes.length === 1 && area(nodes[0]) > 0.85 * stageArea) {
          const blocks = all.filter((el) => el !== nodes[0] && nodes[0].contains(el) && isBlock(el) && area(el) > 0);
          if (blocks.length >= 2) {
            found.push({ code: 'UNEDITABLE_CUSTOM_HTML', box: nodes[0].getAttribute('data-tc-id'), detail: 'Un seul conteneur couvre toute la scène et cache ' + blocks.length + ' blocs : donne un data-tc-id à chacun' });
          }
        }
        all.forEach((el) => {
          if (!hasOwnText(el) || area(el) === 0) return;
          if (parseFloat(getComputedStyle(el).fontSize) < 14 || opacity(el) <= 0.05) return;
          const owner = el.closest(authored);
          if (owner && area(owner) < 0.7 * stageArea) return;
          const text = el.textContent.replace(/\\s+/g, ' ').trim().slice(0, 40);
          found.push({ code: 'UNEDITABLE_CUSTOM_HTML', box: text, detail: 'Texte « ' + text + ' » hors de tout [data-tc-id] de moins de 70 % de la scène' });
        });
        return found;
      })()`,
      returnByValue: true,
    });
    for (const issue of res?.result?.value || []) {
      const key = `${issue.code}:${issue.box}`;
      if (!issues.has(key)) issues.set(key, { timeSec: t, ...issue });
    }
  }
  return [...issues.values()];
}

// Défauts de mise en page qu'une retouche humaine peut assumer. Tout autre code, dont BROKEN_IMAGE, bloque toujours.
const HUMAN_ACCEPTABLE_CODES = new Set(['OUT_OF_FRAME', 'BOTTOM_SAFE_ZONE_INTRUSION', 'BOX_COLLISION']);

async function runDomPreRenderAudit(
  cdp,
  auditTimesSec,
  { width, height, bottomSafeZonePx, allowHumanOverrideWarnings, isCustomHtml, strictEditability }
) {
  const issues = isCustomHtml ? await auditEditability(cdp, auditTimesSec, width, height) : [];

  // MC3: blocking check that every image with a src actually decoded (no silent empty panels)
  const imgCheck = await cdp.send('Runtime.evaluate', {
    expression: `(() => {
      return Array.from(document.querySelectorAll('img')).map((img, idx) => ({
        id: img.id || ('img_' + idx),
        src: img.getAttribute('src') || '',
        complete: img.complete,
        naturalWidth: img.naturalWidth || 0,
        naturalHeight: img.naturalHeight || 0
      }));
    })()`,
    returnByValue: true,
  });
  for (const im of imgCheck?.result?.value || []) {
    if (im.src && (!im.complete || im.naturalWidth === 0 || im.naturalHeight === 0)) {
      issues.push({
        timeSec: 0,
        code: 'BROKEN_IMAGE',
        box: im.id,
        detail: `Image non chargée (${im.src}) : naturalWidth=${im.naturalWidth}`,
      });
    }
  }

  const evalScript = (t) => `(() => {
    if (typeof window.__tcSeek === 'function') window.__tcSeek(${Number(t).toFixed(4)});
    const nodes = Array.from(document.querySelectorAll('[data-mc-box]'));
    const rects = [];
    for (let i = 0; i < nodes.length; i++) {
      const el = nodes[i];
      const st = window.getComputedStyle(el);
      const op = parseFloat(st.opacity || '1');
      if (st.display === 'none' || st.visibility === 'hidden' || op < 0.08) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 2 || r.height < 2) continue;
      rects.push({
        id: el.getAttribute('data-mc-box') || ('box_' + i),
        left: r.left, top: r.top, right: r.right, bottom: r.bottom,
        width: r.width, height: r.height,
        elIndex: i
      });
    }
    const pairs = [];
    for (let a = 0; a < rects.length; a++) {
      for (let b = a + 1; b < rects.length; b++) {
        const na = nodes[rects[a].elIndex];
        const nb = nodes[rects[b].elIndex];
        if (na.contains(nb) || nb.contains(na)) continue;
        const ox = Math.min(rects[a].right, rects[b].right) - Math.max(rects[a].left, rects[b].left);
        const oy = Math.min(rects[a].bottom, rects[b].bottom) - Math.max(rects[a].top, rects[b].top);
        if (ox > 12 && oy > 12) {
          pairs.push({ a: rects[a].id, b: rects[b].id, ox: Math.round(ox), oy: Math.round(oy) });
        }
      }
    }
    return { rects, pairs };
  })()`;

  for (const t of auditTimesSec) {
    const evaluated = await cdp.send('Runtime.evaluate', {
      expression: evalScript(t),
      returnByValue: true,
    });
    const value = evaluated?.result?.value || { rects: [], pairs: [] };
    for (const r of value.rects || []) {
      if (r.left < -4 || r.top < -4 || r.right > width + 4 || r.bottom > height + 4) {
        issues.push({
          timeSec: t,
          code: 'OUT_OF_FRAME',
          box: r.id,
          detail: `Boîte hors cadre à t=${t.toFixed(2)}s (${Math.round(r.left)},${Math.round(r.top)}..${Math.round(r.right)},${Math.round(r.bottom)})`,
        });
      }
      if (bottomSafeZonePx > 0 && r.bottom > height - bottomSafeZonePx + 4) {
        issues.push({
          timeSec: t,
          code: 'BOTTOM_SAFE_ZONE_INTRUSION',
          box: r.id,
          detail: `Boîte dans la zone basse réservée (${Math.round(r.bottom)} > ${height - bottomSafeZonePx}) à t=${t.toFixed(2)}s`,
        });
      }
    }
    for (const p of value.pairs || []) {
      issues.push({
        timeSec: t,
        code: 'BOX_COLLISION',
        box: `${p.a} <-> ${p.b}`,
        detail: `Collision ${p.a} / ${p.b} (${p.ox}x${p.oy}px) à t=${t.toFixed(2)}s`,
      });
    }
  }
  const isWarning = (issue) => (EDITABILITY_CODES.has(issue.code)
    ? !strictEditability
    : allowHumanOverrideWarnings && HUMAN_ACCEPTABLE_CODES.has(issue.code));
  const blockingIssues = issues.filter((issue) => !isWarning(issue));
  const warnings = issues.filter(isWarning);
  return {
    passed: blockingIssues.length === 0,
    allowHumanOverrideWarnings,
    strictEditability,
    checkedTimesSec: auditTimesSec,
    issues: blockingIssues,
    warnings,
  };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!args.job || !fs.existsSync(args.job)) {
    throw new Error('Paramètre --job <job.json> requis.');
  }
  const singleFrames = parseSingleFrames(args);
  const job = JSON.parse(fs.readFileSync(args.job, 'utf8'));
  const width = Number(job.width || 1920);
  const height = Number(job.height || 1080);
  const fps = Number(job.fps || 30);
  const durationSec = Number(job.durationSec || 3.0);
  const sourceInSec = Math.max(0, Number(job.sourceInSec || 0));
  const bottomSafeZonePx = Number(job.bottomSafeZonePx || 0);
  const allowHumanOverrideWarnings = Boolean(job.allowHumanOverrideWarnings);
  const totalFrames = Math.max(1, Math.round(durationSec * fps));
  const auditTimesSec = Array.isArray(job.auditTimesSec) && job.auditTimesSec.length > 0
    ? job.auditTimesSec
    : [0.25, durationSec * 0.5, durationSec * 0.75, durationSec * 0.95].map((v) =>
        Math.round((sourceInSec + Math.min(durationSec, Math.max(0, v))) * 1000) / 1000
      );

  const browserExe = detectBrowserExe(job.browserPath);
  const ffmpegExe = job.ffmpegPath && fs.existsSync(job.ffmpegPath) ? job.ffmpegPath : 'ffmpeg';
  const codec = singleFrames ? null : detectH264Codec(ffmpegExe);
  const port = await getFreePort();
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), TEMP_PROFILE_PREFIX));
  seedIsolatedProfilePreferences(profileDir);
  sweepStaleTempProfiles(profileDir);

  let browserProc = null;
  let cdp = null;
  try {
    browserProc = spawn(
      browserExe,
      buildIsolatedBrowserArgs(port, profileDir, width, height),
      { stdio: 'ignore', windowsHide: true }
    );

    const wsUrl = await waitForWsUrl(port);
    cdp = new CdpClient(wsUrl);
    const cdpExceptions = [];
    cdp.onEvent('Runtime.exceptionThrown', (params) => {
      cdpExceptions.push(describeCdpException(params.exceptionDetails));
    });
    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });

    const pageUrl = pathToFileURL(path.resolve(job.htmlPath)).href;
    await cdp.send('Page.navigate', { url: pageUrl });

    const readyStart = Date.now();
    let ready = false;
    while (Date.now() - readyStart < 10000) {
      const res = await cdp.send('Runtime.evaluate', {
        expression: 'Boolean(window.__tcReady && typeof window.__tcSeek === "function")',
        returnByValue: true,
      });
      if (res?.result?.value === true) {
        ready = true;
        break;
      }
      await new Promise((r) => setTimeout(r, 80));
    }
    if (!ready) {
      throw new Error('Scène Motion Craft non prête (__tcReady absent après 10 s).');
    }

    await waitForAssetsLoaded(cdp, 4000);

    const loadErrors = await collectScriptErrors(cdp, cdpExceptions);
    if (loadErrors.length > 0) {
      reportScriptErrors(loadErrors);
      return;
    }

    const domElements = await collectDomElements(cdp);
    if (singleFrames) {
      await captureSingleFrames(cdp, singleFrames);
      const frameErrors = await collectScriptErrors(cdp, cdpExceptions);
      if (frameErrors.length > 0) {
        reportScriptErrors(frameErrors);
        return;
      }
      console.log(JSON.stringify({ ok: true, mode: 'single_frame', width, height, frames: singleFrames, domElements }));
      return;
    }

    const audit = await runDomPreRenderAudit(cdp, auditTimesSec, {
      width,
      height,
      bottomSafeZonePx,
      allowHumanOverrideWarnings,
      isCustomHtml: job.component === 'custom_html',
      strictEditability: Boolean(job.strictEditability),
    });
    // L'audit parcourt la scène : une erreur de script peut n'apparaître qu'ici.
    const seekErrors = await collectScriptErrors(cdp, cdpExceptions);
    if (seekErrors.length > 0) {
      reportScriptErrors(seekErrors);
      return;
    }
    if (!audit.passed) {
      const report = { ok: false, stage: 'dom_pre_render_audit', audit };
      console.log(JSON.stringify(report));
      process.exitCode = 2;
      return;
    }

    fs.mkdirSync(path.dirname(path.resolve(job.outputMp4Path)), { recursive: true });
    const ffArgs = [
      '-y',
      '-hide_banner',
      '-loglevel',
      'error',
      '-f',
      'image2pipe',
      '-vcodec',
      'png',
      '-r',
      String(fps),
      '-i',
      '-',
      '-c:v',
      codec,
      '-b:v',
      '6M',
      '-pix_fmt',
      'yuv420p',
      '-movflags',
      '+faststart',
      job.outputMp4Path,
    ];
    const ff = spawn(ffmpegExe, ffArgs, { stdio: ['pipe', 'ignore', 'pipe'], windowsHide: true });
    let ffErr = '';
    ff.stderr.on('data', (chunk) => {
      ffErr += String(chunk);
    });

    for (let f = 0; f < totalFrames; f += 1) {
      const t = sourceInSec + f / fps;
      await cdp.send('Runtime.evaluate', {
        expression: `window.__tcSeek(${t.toFixed(6)}); true;`,
        returnByValue: true,
      });
      const shot = await cdp.send('Page.captureScreenshot', {
        format: 'png',
        fromSurface: true,
      });
      const buf = Buffer.from(shot.data, 'base64');
      if (!ff.stdin.write(buf)) {
        await new Promise((resolve) => ff.stdin.once('drain', resolve));
      }
    }
    ff.stdin.end();
    const exitCode = await new Promise((resolve) => ff.on('close', resolve));
    if (exitCode !== 0) {
      throw new Error(`FFmpeg (${codec}) a échoué (code ${exitCode}) : ${ffErr.trim()}`);
    }

    // Contrôle final : une erreur déclenchée au-delà de 95 % de la durée ne doit jamais passer en ok: true.
    const renderErrors = await collectScriptErrors(cdp, cdpExceptions);
    if (renderErrors.length > 0) {
      try {
        if (fs.existsSync(job.outputMp4Path)) fs.unlinkSync(job.outputMp4Path);
      } catch {
        // ignore
      }
      reportScriptErrors(renderErrors);
      return;
    }

    console.log(
      JSON.stringify({
        ok: true,
        codec,
        framesRendered: totalFrames,
        fps,
        sourceInSec,
        width,
        height,
        outputMp4Path: job.outputMp4Path,
        domElements,
        audit,
      })
    );
  } finally {
    if (cdp) {
      try {
        await Promise.race([cdp.send('Browser.close'), new Promise((r) => setTimeout(r, 500))]);
      } catch {
        // ignore
      }
      cdp.close();
    }
    await terminateProcessTree(browserProc);
    await removeDirWithRetries(profileDir, 18);
  }
}

main().catch((err) => {
  console.error(err instanceof Error ? err.message : String(err));
  process.exit(1);
});
