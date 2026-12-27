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
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { spawn } from 'node:child_process';
import {
  CdpClient,
  TEMP_PROFILE_PREFIX,
  buildIsolatedBrowserArgs,
  detectBrowserExe,
  detectH264Encoder,
  getFreePort,
  removeDirWithRetries,
  seedIsolatedProfilePreferences,
  sweepStaleTempProfiles,
  terminateProcessTree,
  waitForWsUrl,
} from './tc-browser-session.mjs';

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
  const encoder = singleFrames ? null : detectH264Encoder(ffmpegExe);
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
      '-vf',
      'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p',
      ...encoder.args(fps),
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
      throw new Error(`FFmpeg (${encoder.codec}) a échoué (code ${exitCode}) : ${ffErr.trim()}`);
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
        codec: encoder.codec,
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
