// Capture propre 1920x1080 d'une page officielle via CEF intégré (Lot B — BenchLab / preuves web).
import { createHash } from 'node:crypto';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { connectPage, targets } from './cdp.mjs';
import { submit } from './core.mjs';

const REPO_ROOT = fileURLToPath(new URL('../../../', import.meta.url));
const delay = (ms) => new Promise((r) => setTimeout(r, ms));

function validatePublicHttpsUrl(rawUrl) {
  let parsed;
  try {
    parsed = new URL(String(rawUrl || '').trim());
  } catch {
    throw new Error('URL HTTPS valide requise pour capture-web-proof.');
  }
  if (parsed.protocol !== 'https:' || parsed.username || parsed.password) {
    throw new Error('Seules les URLs https:// sans identifiants sont autorisées.');
  }
  const h = parsed.hostname.toLowerCase();
  if (
    h === 'localhost' ||
    h === '127.0.0.1' ||
    h === '::1' ||
    h.endsWith('.local') ||
    /^10\./u.test(h) ||
    /^192\.168\./u.test(h)
  ) {
    throw new Error('Hôte local/privé interdit pour capture-web-proof.');
  }
  return parsed;
}

function safeSlug(value) {
  return (
    String(value || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/gu, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/gu, '-')
      .replace(/^-+|-+$/gu, '')
      .slice(0, 48) || 'web-proof'
  );
}

export async function captureWebProof(executable, options = {}) {
  const url = validatePublicHttpsUrl(options.url);
  const folderId = String(options.folderId || '').trim();
  if (!/^\d{8,}$/u.test(folderId)) {
    throw new Error('--folder-id numérique (>= 8 chiffres) requis pour capture-web-proof.');
  }
  const timeoutMs = Math.min(15_000, Math.max(2_000, Number(options.timeoutMs || 8_000)));
  const width = 1920;
  const height = 1080;

  await submit(executable, { command: { action: 'browser_navigate', url: url.href } }, options);
  const deadline = Date.now() + timeoutMs;
  let target = null;
  while (Date.now() < deadline) {
    const inv = await targets(executable, 'chrome_sites');
    target = inv.targets.find((t) => {
      try {
        return new URL(t.url).hostname === url.hostname;
      } catch {
        return false;
      }
    });
    if (target) break;
    await delay(350);
  }
  if (!target) {
    throw new Error(`Onglet CEF introuvable pour ${url.hostname} après ${timeoutMs} ms.`);
  }

  const page = await connectPage(executable, 'chrome_sites', target.id);
  try {
    await page.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
    while (Date.now() < deadline) {
      const st = await page.send('Runtime.evaluate', {
        expression: 'document.readyState',
        returnByValue: true,
      });
      if (st?.result?.value === 'complete') break;
      await delay(300);
    }
    await delay(400);
    const shot = await page.send('Page.captureScreenshot', { format: 'png' });
    const bytes = Buffer.from(shot.data || '', 'base64');
    if (!bytes.length) {
      throw new Error('Capture PNG vide retournée par CEF.');
    }
    const sha256 = createHash('sha256').update(bytes).digest('hex');
    const outDir = path.join(REPO_ROOT, 'medias', folderId, '01_sources', 'references');
    await mkdir(outDir, { recursive: true });
    const slug = safeSlug(`${url.hostname}-${url.pathname.split('/').filter(Boolean).slice(0, 2).join('-')}`);
    const fileName = `webproof_${slug}_${sha256.slice(0, 8)}.png`;
    const absPath = path.join(outDir, fileName);
    await writeFile(absPath, bytes);

    return {
      schema_version: 1,
      ok: true,
      folder_id: folderId,
      source_url: url.href,
      media_path: absPath,
      relative_media_path: `01_sources/references/${fileName}`,
      sha256,
      bytes: bytes.length,
      width,
      height,
      provenance: 'official_web_proof_capture',
    };
  } finally {
    try {
      await page.send('Emulation.clearDeviceMetricsOverride', {});
    } catch {
      // ignore cleanup error
    }
    page.close();
  }
}
