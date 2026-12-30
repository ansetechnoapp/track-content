// Capture propre 1920x1080 d'une page officielle via la CLI Rust native (`browser open --screenshot`).
import { createHash } from 'node:crypto';
import { mkdir, readFile, rename, unlink } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { native } from './core.mjs';

const REPO_ROOT = fileURLToPath(new URL('../../../', import.meta.url));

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
  const timeoutMs = Math.min(180_000, Math.max(15_000, Number(options.timeoutMs || 30_000)));
  const waitMs = Math.min(10_000, Math.max(400, Number(options.waitMs || 600)));
  const outDir = path.join(REPO_ROOT, 'medias', folderId, '01_sources', 'references');
  await mkdir(outDir, { recursive: true });
  const tempPath = path.join(outDir, `.webproof-${process.pid}-${Date.now()}.tmp.png`);

  const args = [
    'browser',
    'open',
    url.href,
    '--screenshot',
    tempPath,
    '--wait-ms',
    String(waitMs),
    '--timeout-ms',
    String(timeoutMs),
  ];
  if (options.browserProfile) {
    args.push('--session', String(options.browserProfile));
  }

  let result;
  try {
    result = await native(executable, args);
    if (!result?.ok) {
      await unlink(tempPath).catch(() => {});
      throw new Error(
        result?.message ||
          `Capture web-proof refusée par CEF (${result?.status || 'inconnu'}).`,
      );
    }
    const bytes = await readFile(tempPath);
    if (!bytes.length) {
      await unlink(tempPath).catch(() => {});
      throw new Error('Capture PNG vide retournée par CEF.');
    }
    const sha256 = createHash('sha256').update(bytes).digest('hex');
    const slug = safeSlug(`${url.hostname}-${url.pathname.split('/').filter(Boolean).slice(0, 2).join('-')}`);
    const fileName = `webproof_${slug}_${sha256.slice(0, 8)}.png`;
    const absPath = path.join(outDir, fileName);
    await rename(tempPath, absPath);

    return {
      schema_version: 1,
      ok: true,
      folder_id: folderId,
      source_url: result.url || url.href,
      media_path: absPath,
      relative_media_path: `01_sources/references/${fileName}`,
      sha256,
      bytes: bytes.length,
      width: 1920,
      height: 1080,
      provenance: 'official_web_proof_capture',
    };
  } catch (error) {
    await unlink(tempPath).catch(() => {});
    throw error;
  }
}
