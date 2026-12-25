#!/usr/bin/env node
/**
 * Rend les calques et les images composites de l’export natif dans un navigateur Edge isolé.
 *
 * Une session sert plusieurs segments : une ligne JSON `{ "jobPath": "…" }` par segment sur stdin.
 * Sur stdout, des paquets binaires : `TCF1`, type (0 BGRA prémultiplié, 1 PNG, 2 fin de segment,
 * 3 erreur), puis trois entiers u32 petit-boutistes : première image, durée en images, longueur.
 * Un palier immobile ne produit qu’un paquet, quelle que soit sa durée. Aucune balise vidéo ici.
 */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { pathToFileURL } from 'node:url';
import { spawn } from 'node:child_process';
import {
  CdpClient,
  TEMP_PROFILE_PREFIX,
  buildIsolatedBrowserArgs,
  detectBrowserExe,
  getFreePort,
  removeDirWithRetries,
  seedIsolatedProfilePreferences,
  sweepStaleTempProfiles,
  terminateProcessTree,
  waitForWsUrl,
} from './tc-browser-session.mjs';

const PACKET = { png: 1, end: 2, error: 3 };
const STAGE_PAGE = new URL('./tc-osr-stage.html', import.meta.url);

async function writePacket(type, start, duration, payload = Buffer.alloc(0)) {
  const header = Buffer.alloc(17);
  header.write('TCF1', 0, 'latin1');
  header.writeUInt8(type, 4);
  header.writeUInt32LE(start, 5);
  header.writeUInt32LE(duration, 9);
  header.writeUInt32LE(payload.length, 13);
  process.stdout.write(header);
  if (!process.stdout.write(payload)) {
    await new Promise((resolve) => process.stdout.once('drain', resolve));
  }
}

async function evaluate(cdp, expression) {
  const res = await cdp.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (res.exceptionDetails) {
    const thrown = res.exceptionDetails.exception;
    throw new Error(String(thrown?.description ?? thrown?.value ?? res.exceptionDetails.text).split('\n')[0]);
  }
  return res.result?.value;
}

class StageSession {
  #profileDir = fs.mkdtempSync(path.join(os.tmpdir(), TEMP_PROFILE_PREFIX));
  #browser = null;
  #cdp = null;
  #size = '';

  async open() {
    seedIsolatedProfilePreferences(this.#profileDir);
    sweepStaleTempProfiles(this.#profileDir);
    const port = await getFreePort();
    this.#browser = spawn(
      detectBrowserExe(process.env.TC_MOTION_BROWSER),
      buildIsolatedBrowserArgs(port, this.#profileDir, 1920, 1080, { webgl: true }),
      { stdio: 'ignore', windowsHide: true },
    );
    this.#cdp = new CdpClient(await waitForWsUrl(port));
    await this.#cdp.send('Page.enable');
    await this.#cdp.send('Runtime.enable');
    // Sans fond blanc par défaut, la capture garde la transparence des calques.
    await this.#cdp.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
    await this.#cdp.send('Page.navigate', { url: STAGE_PAGE.href });
    const deadline = Date.now() + 15000;
    while (!(await evaluate(this.#cdp, 'Boolean(window.__tcDrive && window.__tcStep)').catch(() => false))) {
      if (Date.now() > deadline) {
        throw new Error('Le moteur de scène partagé ne démarre pas (tc-scene-engine.js absent ou invalide).');
      }
      await new Promise((resolve) => setTimeout(resolve, 60));
    }
  }

  async render(jobPath) {
    const { outputWidth: width, outputHeight: height } = JSON.parse(fs.readFileSync(jobPath, 'utf8'));
    if (this.#size !== `${width}x${height}`) {
      await this.#cdp.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
      this.#size = `${width}x${height}`;
    }
    await evaluate(this.#cdp, `window.__tcLoad(${JSON.stringify(pathToFileURL(path.resolve(jobPath)).href)})`);
    for (;;) {
      const run = await evaluate(this.#cdp, 'window.__tcStep()');
      if (run.done) break;
      const shot = await this.#cdp.send('Page.captureScreenshot', {
        format: 'png',
        fromSurface: true,
        optimizeForSpeed: true,
      });
      await writePacket(PACKET.png, run.start, run.duration, Buffer.from(shot.data, 'base64'));
    }
  }

  async close() {
    if (this.#cdp) {
      await Promise.race([
        this.#cdp.send('Browser.close').catch(() => undefined),
        new Promise((resolve) => setTimeout(resolve, 500)),
      ]);
      this.#cdp.close();
    }
    await terminateProcessTree(this.#browser);
    await removeDirWithRetries(this.#profileDir);
  }
}

async function main() {
  const session = new StageSession();
  try {
    await session.open();
    // La fermeture de stdin termine la session : aucun navigateur ne survit à l’export.
    for await (const line of readline.createInterface({ input: process.stdin })) {
      if (!line.trim()) continue;
      try {
        await session.render(JSON.parse(line).jobPath);
        await writePacket(PACKET.end, 0, 0);
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        await writePacket(PACKET.error, 0, 0, Buffer.from(message, 'utf8'));
      }
    }
  } finally {
    await session.close();
  }
}

main().catch(async (error) => {
  const message = error instanceof Error ? error.message : String(error);
  await writePacket(PACKET.error, 0, 0, Buffer.from(message, 'utf8'));
  process.exitCode = 1;
});
