// Outils communs aux tests de l'export natif : FFmpeg embarqué et vraie page de scène dans Edge.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import {
  CdpClient,
  TEMP_PROFILE_PREFIX,
  buildIsolatedBrowserArgs,
  detectBrowserExe,
  getFreePort,
  removeDirWithRetries,
  seedIsolatedProfilePreferences,
  terminateProcessTree,
  waitForWsUrl,
} from '../../resources/motion-runtimes/tc-browser-session.mjs';

export const DESKTOP_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
export const RUNTIMES_DIR = path.join(DESKTOP_DIR, 'resources', 'motion-runtimes');
const TOOLS_DIR = path.join(DESKTOP_DIR, 'runtime');

/** Étiquettes et conversion communes à tous les segments de l'export. */
/**
 * Image d'une vidéo en RVB : sans l'arrondi rapide de FFmpeg, qui assombrit, ni étiquette BT.709,
 * qu'un navigateur convertirait en assombrissant aussi.
 */
export const EXACT_RGB = 'scale=in_color_matrix=bt709:in_range=tv:out_range=pc:flags=bicubic+accurate_rnd+full_chroma_int,format=rgb24,setparams=color_primaries=bt709:color_trc=iec61966-2-1';
export const TO_MASTER = 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv,setsar=1';

function run(tool, args, options = {}) {
  const result = spawnSync(path.join(TOOLS_DIR, `${tool}.exe`), args, {
    windowsHide: true, maxBuffer: 64 * 1024 * 1024, timeout: 180_000, ...options,
  });
  if (result.error || result.status !== 0) {
    throw new Error(`${tool} : ${result.error?.message ?? String(result.stderr).slice(-2000)}`);
  }
  return result;
}

/** Lance le FFmpeg embarqué ; rend `{ stdout, stderr }` en octets. */
export const ffmpeg = (args, options) => run('ffmpeg', ['-hide_banner', '-nostdin', '-y', ...args], options);

export const ffprobe = (file, ...extra) => JSON.parse(
  run('ffprobe', ['-v', 'error', '-of', 'json', '-show_streams', '-show_format', ...extra, file]).stdout,
);

/** Sonie intégrée et crête vraie d'un fichier, mesurées par `ebur128`. */
export function measureLoudness(file) {
  const log = String(ffmpeg(['-i', file, '-map', '0:a:0', '-af', 'ebur128=peak=true', '-f', 'null', '-']).stderr);
  const summary = log.slice(log.lastIndexOf('Summary:'));
  return {
    integrated: Number(/\bI:\s*(-?[\d.]+) LUFS/.exec(summary)?.[1]),
    truePeak: Number(/\bPeak:\s*(-?[\d.]+) dBFS/.exec(summary)?.[1]),
  };
}

/** Pixels RVBA d'un PNG : `at(x, y)` rend `[r, v, b, a]`. */
export function readPng(png, width) {
  const { stdout } = ffmpeg(['-loglevel', 'error', '-f', 'png_pipe', '-i', 'pipe:0', '-f', 'rawvideo', '-pix_fmt', 'rgba', 'pipe:1'], { input: png });
  return { at: (x, y) => [...stdout.subarray((y * width + x) * 4, (y * width + x) * 4 + 4)] };
}

/** Page d'export réelle (`tc-osr-stage.html` + `tc-scene-engine.js`) dans un Edge isolé. */
export async function openStagePage(width, height) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), TEMP_PROFILE_PREFIX));
  seedIsolatedProfilePreferences(profile);
  const port = await getFreePort();
  const browser = spawn(
    detectBrowserExe(process.env.TC_MOTION_BROWSER),
    buildIsolatedBrowserArgs(port, profile, width, height, { webgl: true }),
    { stdio: 'ignore', windowsHide: true },
  );
  let cdp = null;
  const close = async () => {
    cdp?.close();
    await terminateProcessTree(browser);
    await removeDirWithRetries(profile);
  };
  const evaluate = async (expression) => {
    const answer = await cdp.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (answer.exceptionDetails) {
      throw new Error(answer.exceptionDetails.exception?.description ?? answer.exceptionDetails.text);
    }
    return answer.result?.value;
  };
  try {
    cdp = new CdpClient(await waitForWsUrl(port));
    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    await cdp.send('Page.navigate', { url: pathToFileURL(path.join(RUNTIMES_DIR, 'tc-osr-stage.html')).href });
    const deadline = Date.now() + 15_000;
    while (!(await evaluate('Boolean(window.__tcDrive)').catch(() => false))) {
      if (Date.now() > deadline) throw new Error('tc-scene-engine.js ne démarre pas : lancer pnpm build.');
      await new Promise((resolve) => setTimeout(resolve, 60));
    }
  } catch (error) {
    await close();
    throw error;
  }
  return {
    close,
    setJob: (job) => evaluate(`window.__tcDrive.setJob(${JSON.stringify(job)})`),
    /** Image PNG du montage à `frame`, comptée depuis le début du segment chargé. */
    async paint(frame) {
      await evaluate(`window.__tcRenderSpanFrame(${frame})`);
      const shot = await cdp.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
      return Buffer.from(shot.data, 'base64');
    },
  };
}
