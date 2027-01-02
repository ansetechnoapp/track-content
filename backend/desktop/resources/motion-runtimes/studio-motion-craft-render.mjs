#!/usr/bin/env node
/**
 * Track Content — Native Motion Craft 30 fps Renderer + Blocking DomPreRenderAudit
 * (Lots MC1 + MC2 + MC3 + LS4-A + LS4-A.1 Edge Isolation + LS4-B sourceInSec + M3-v1 Audit).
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
import { runDomPreRenderAudit } from './dom-pre-render-audit.mjs';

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
    const shot = await cdp.send('Page.captureScreenshot', { format: 'png', fromSurface: true, optimizeForSpeed: true });
    fs.mkdirSync(path.dirname(path.resolve(frame.outPng)), { recursive: true });
    fs.writeFileSync(frame.outPng, Buffer.from(shot.data, 'base64'));
  }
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
  const fromStudioUi = Boolean(job.fromStudioUi);
  const overriddenElementIds = Array.isArray(job.overriddenElementIds) ? job.overriddenElementIds : [];
  const designTokens = job.designTokens && typeof job.designTokens === 'object' ? job.designTokens : {};
  const fullBleed = Boolean(job.fullBleed);
  const useThree = Boolean(job.useThree);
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
      durationSec,
      sourceInSec,
      bottomSafeZonePx,
      allowHumanOverrideWarnings,
      fromStudioUi,
      overriddenElementIds,
      designTokens,
      isCustomHtml: job.component === 'custom_html',
      strictEditability: Boolean(job.strictEditability),
      fullBleed,
      useThree,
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
        optimizeForSpeed: true, // PNG sans perte mais moins compressé : FFmpeg le relit aussitôt.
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
