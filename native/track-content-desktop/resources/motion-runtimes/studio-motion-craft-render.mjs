#!/usr/bin/env node
/**
 * Track Content — Native Motion Craft 30 fps Renderer + Blocking DomPreRenderAudit (Lots MC1 + MC2 + MC3).
 * Zero external dependencies: Node 22 built-ins + headless Edge/Chrome CDP + embedded ffmpeg.exe.
 */
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { spawn, spawnSync } from 'node:child_process';

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === '--job' && i + 1 < argv.length) {
      out.job = argv[i + 1];
      i += 1;
    }
  }
  return out;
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
  await Promise.race([exitPromise, new Promise((r) => setTimeout(r, 450))]);
  if (proc.exitCode === null) {
    if (process.platform === 'win32' && proc.pid) {
      spawnSync('taskkill', ['/PID', String(proc.pid), '/T', '/F'], {
        stdio: 'ignore',
        windowsHide: true,
        timeout: 4000,
      });
    } else {
      try {
        proc.kill('SIGKILL');
      } catch {
        // ignore
      }
    }
    await Promise.race([exitPromise, new Promise((r) => setTimeout(r, 600))]);
  }
}

async function removeDirWithRetries(dirPath, attempts = 6) {
  for (let i = 0; i < attempts; i += 1) {
    try {
      fs.rmSync(dirPath, { recursive: true, force: true });
      if (!fs.existsSync(dirPath)) return;
    } catch {
      // wait for Windows file handles to flush
    }
    await new Promise((r) => setTimeout(r, 150 * (i + 1)));
  }
}

class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.seq = 0;
    this.pending = new Map();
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
      }
    });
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

async function runDomPreRenderAudit(cdp, auditTimesSec, width, height, bottomSafeZonePx) {
  const issues = [];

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
  return {
    passed: issues.length === 0,
    checkedTimesSec: auditTimesSec,
    issues,
  };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!args.job || !fs.existsSync(args.job)) {
    throw new Error('Paramètre --job <job.json> requis.');
  }
  const job = JSON.parse(fs.readFileSync(args.job, 'utf8'));
  const width = Number(job.width || 1920);
  const height = Number(job.height || 1080);
  const fps = Number(job.fps || 30);
  const durationSec = Number(job.durationSec || 3.0);
  const bottomSafeZonePx = Number(job.bottomSafeZonePx || 0);
  const totalFrames = Math.max(1, Math.round(durationSec * fps));
  const auditTimesSec = Array.isArray(job.auditTimesSec) && job.auditTimesSec.length > 0
    ? job.auditTimesSec
    : [0.25, durationSec * 0.5, durationSec * 0.75, durationSec * 0.95].map((v) =>
        Math.round(Math.min(durationSec, Math.max(0, v)) * 1000) / 1000
      );

  const browserExe = detectBrowserExe(job.browserPath);
  const ffmpegExe = job.ffmpegPath && fs.existsSync(job.ffmpegPath) ? job.ffmpegPath : 'ffmpeg';
  const codec = detectH264Codec(ffmpegExe);
  const port = await getFreePort();
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tc-mc-cdp-'));

  let browserProc = null;
  let cdp = null;
  try {
    browserProc = spawn(
      browserExe,
      [
        '--headless=new',
        '--disable-gpu',
        '--no-first-run',
        '--no-default-browser-check',
        '--hide-scrollbars',
        '--mute-audio',
        '--allow-file-access-from-files',
        `--remote-debugging-port=${port}`,
        `--user-data-dir=${profileDir}`,
        `--window-size=${width},${height}`,
        'about:blank',
      ],
      { stdio: 'ignore', windowsHide: true }
    );

    const wsUrl = await waitForWsUrl(port);
    cdp = new CdpClient(wsUrl);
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

    const audit = await runDomPreRenderAudit(cdp, auditTimesSec, width, height, bottomSafeZonePx);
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
      const t = f / fps;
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

    console.log(
      JSON.stringify({
        ok: true,
        codec,
        framesRendered: totalFrames,
        fps,
        width,
        height,
        outputMp4Path: job.outputMp4Path,
        audit,
      })
    );
  } finally {
    if (cdp) {
      try {
        await Promise.race([cdp.send('Browser.close'), new Promise((r) => setTimeout(r, 400))]);
      } catch {
        // ignore
      }
      cdp.close();
    }
    await terminateProcessTree(browserProc);
    await removeDirWithRetries(profileDir, 6);
  }
}

main().catch((err) => {
  console.error(err instanceof Error ? err.message : String(err));
  process.exit(1);
});
