import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { open, realpath, rename, rm, stat } from 'node:fs/promises';
import path from 'node:path';

const HOSTS = {
  pexels: ['videos.pexels.com', 'images.pexels.com'],
  pixabay: ['pixabay.com', 'cdn.pixabay.com'],
  mixkit: ['assets.mixkit.co'],
  openverse: ['api.openverse.org'],
  coverr: ['cdn.coverr.co'],
  blender: ['download.blender.org', 'durian.blender.org'],
  'clip.cafe': ['clip.cafe'],
  wikimedia: ['upload.wikimedia.org', 'commons.wikimedia.org'],
  'internet-archive': ['archive.org', '.archive.org'],
  nasa: ['images-assets.nasa.gov', 'images.nasa.gov'],
  'met-museum': ['images.metmuseum.org', 'collectionapi.metmuseum.org'],
  'art-institute-chicago': ['www.artic.edu', 'api.artic.edu'],
  loc: ['tile.loc.gov', 'www.loc.gov', 'loc.gov', 'cdn.loc.gov'],
};

const MIME_TO_EXT = Object.freeze({
  'image/jpeg': '.jpg',
  'image/jpg': '.jpg',
  'image/png': '.png',
  'image/webp': '.webp',
  'image/gif': '.gif',
  'image/svg+xml': '.svg',
  'video/mp4': '.mp4',
  'video/webm': '.webm',
  'video/ogg': '.ogv',
  'application/ogg': '.ogv',
  'video/quicktime': '.mov',
});

export function inferMediaExtension(item = {}) {
  const mime = String(item.mime || item.mimeType || '').split(';')[0].trim().toLowerCase();
  if (mime && MIME_TO_EXT[mime]) return MIME_TO_EXT[mime];
  const rawUrl = String(item.downloadUrl || item.localPath || '').split('?')[0].split('#')[0];
  const ext = path.extname(rawUrl).toLowerCase();
  if (['.jpg', '.jpeg', '.png', '.webp', '.gif', '.svg', '.mp4', '.webm', '.ogv', '.mov'].includes(ext)) {
    return ext === '.jpeg' ? '.jpg' : ext;
  }
  if (item.kind === 'svg') return '.svg';
  return item.kind === 'video' ? '.mp4' : '.jpg';
}

function isAllowedHost(provider, hostname) {
  const allowed = HOSTS[provider] || [];
  const host = String(hostname || '').toLowerCase();
  return allowed.some((entry) =>
    entry.startsWith('.') ? host.endsWith(entry) : host === entry,
  );
}

export function confinedPath(root, value) {
  const resolved = path.resolve(root, value);
  const relative = path.relative(root, resolved);
  if (!relative || relative.startsWith('..') || path.isAbsolute(relative)) throw new Error('Chemin hors du dossier de recherche.');
  return resolved;
}

export function validateAsset(asset, root, { mediaRoot } = {}) {
  if (!/^[a-z0-9][a-z0-9._-]{0,100}$/i.test(asset.id || '')) throw new Error('Identifiant média invalide.');
  if (!HOSTS[asset.provider]) throw new Error('Fournisseur sans parcours public documenté.');
  if (!['video', 'image'].includes(asset.kind)) throw new Error('Type média invalide.');
  if (!['production_candidate', 'reference_only'].includes(asset.usage)) throw new Error('Usage explicite requis.');
  if (asset.provider === 'clip.cafe' && asset.usage !== 'reference_only') throw new Error('Clip.Cafe reste une référence; droits de production non établis.');
  for (const key of ['sourceUrl', 'downloadUrl', 'licenseUrl']) {
    const url = new URL(asset[key]);
    if (url.protocol !== 'https:' || url.username || url.password) throw new Error('URL publique HTTPS requise.');
    if (key === 'downloadUrl' && !isAllowedHost(asset.provider, url.hostname)) throw new Error('Hôte de téléchargement non documenté.');
    if (key === 'downloadUrl' && asset.provider === 'pixabay' && url.hostname === 'pixabay.com') {
      // Pixabay's documented photo API returns observed /get/ URLs on the
      // site host; those URLs redirect to cdn.pixabay.com. Keep this route
      // narrowly limited to opaque 1280px JPEGs so ordinary site pages are
      // never treated as downloadable assets.
      if (asset.kind !== 'image' || !/^\/get\/g[0-9a-f]+_1280\.jpg$/i.test(url.pathname)) {
        throw new Error('Téléchargement Pixabay sur pixabay.com limité aux URL photo /get/*_1280.jpg observées.');
      }
    }
    if (key === 'downloadUrl' && asset.provider === 'openverse') {
      if (!/^\/v1\/images\/[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\/thumb\/$/i.test(url.pathname) || [...url.searchParams].length !== 1 || url.searchParams.get('full_size') !== 'true') {
        throw new Error('Téléchargement Openverse limité à son proxy image pleine taille.');
      }
      if (asset.kind !== 'image') throw new Error('Openverse fournit ici des images, pas des B-rolls vidéo.');
      if (!['cc0', 'pdm', 'by', 'by-sa'].includes(String(asset.licenseCode || '').toLowerCase())) throw new Error('Licence Openverse non autorisée par ce parcours.');
      const licenseUrl = new URL(asset.licenseUrl);
      if (licenseUrl.hostname !== 'creativecommons.org') throw new Error('URL de licence Creative Commons inattendue.');
    }
    if (key === 'downloadUrl' && asset.provider === 'coverr') {
      if (asset.kind !== 'video' || !/^\/videos\/[a-z0-9-]+\/(?:360p|480p|720p|1080p|2160p)\.mp4$/i.test(url.pathname)) {
        throw new Error('Téléchargement Coverr limité aux MP4 publics observés du lecteur.');
      }
    }
    if (key !== 'downloadUrl' && url.search) throw new Error('Les liens de provenance ne doivent pas contenir de jeton.');
    if ([...url.searchParams.keys()].some(k => /token|secret|key|signature|credential/i.test(k))) throw new Error('URL avec secret refusée.');
  }
  for (const key of ['title', 'creator', 'licenseName', 'licenseCheckedAt', 'urlObservedAt']) {
    if (typeof asset[key] !== 'string' || !asset[key].trim()) throw new Error('Provenance incomplète : ' + key);
  }
  if (asset.mediaStorage === "media-hub") {
    if (!mediaRoot || path.isAbsolute(asset.localPath)) throw new Error("Un média du hub exige un chemin relatif et sa racine médias.");
    const resolved = path.resolve(mediaRoot, asset.localPath);
    const relative = path.relative(path.resolve(mediaRoot), resolved);
    if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) throw new Error("Chemin de média hors du hub partagé.");
    return resolved;
  }
  if (asset.mediaStorage && asset.mediaStorage !== "project") throw new Error("Stockage média non pris en charge.");
  return confinedPath(root, asset.localPath);
}

export function normalizeMediaHubAsset(asset, folderId) {
  const localPath = String(asset?.localPath || "").replaceAll("\\", "/").replace(/^\.\//u, "");
  let normalizedPath = localPath;
  if (normalizedPath.startsWith(`hub/${folderId}/`)) normalizedPath = normalizedPath.slice("hub/".length);
  if (normalizedPath.startsWith(`medias/${folderId}/`)) normalizedPath = normalizedPath.slice("medias/".length);
  const hasProjectHubPrefix = normalizedPath.startsWith(`${folderId}/`);
  if (asset?.mediaStorage !== "media-hub" && !hasProjectHubPrefix) return asset;
  if (!/^[0-9]{8,}$/u.test(folderId) || !hasProjectHubPrefix) {
    throw new Error("Le média du hub doit rester sous le dossier du projet indiqué.");
  }
  return { ...asset, mediaStorage: "media-hub", localPath: normalizedPath };
}

export function resolveMediaHubAssetPath(asset, folderId, root, mediaRoot) {
  const normalized = normalizeMediaHubAsset(asset, folderId);
  if (normalized?.mediaStorage !== "media-hub") return null;
  const resolved = validateAsset(normalized, root, { mediaRoot });
  const expectedCategory = normalized.kind === "video" ? "01_sources/b-roll" : "01_sources/images";
  const categoryRoot = path.resolve(mediaRoot, folderId, expectedCategory);
  const relative = path.relative(categoryRoot, resolved);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) {
    throw new Error("Le média du hub doit rester dans sa catégorie B-roll ou image.");
  }
  return resolved;
}

export async function verifyMediaHubAssetPath(filePath, folderId, mediaRoot, asset) {
  const realPath = await realpath(filePath);
  const metadata = await stat(realPath);
  if (!metadata.isFile()) throw new Error("Le média du hub ne désigne pas un fichier régulier.");
  const projectRoot = path.resolve(mediaRoot, folderId);
  const categoryRoot = path.resolve(projectRoot, asset.kind === "video" ? "01_sources/b-roll" : "01_sources/images");
  const relative = path.relative(categoryRoot, realPath);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) {
    throw new Error("Le média résolu sort de sa catégorie B-roll ou image.");
  }
  return realPath;
}

export async function sha256File(file) {
  const hash = createHash('sha256');
  for await (const bytes of createReadStream(file)) hash.update(bytes);
  return hash.digest('hex');
}

export async function acquireAsset(asset, destination, { maxBytes = 100 * 1024 * 1024 } = {}) {
  const signal = AbortSignal.timeout(120000);
  const headers = { 'User-Agent': 'TrackContentMediaResearch/1.0 (local production pipeline)' };
  let url = asset.downloadUrl;
  let response;
  for (let attempt = 0; attempt < 5; attempt++) {
    const host = new URL(url).hostname;
    if (!isAllowedHost(asset.provider, host)) throw new Error('Redirection hors fournisseur.');
    response = await fetch(url, { redirect: 'manual', signal, headers });
    if (![301, 302, 303, 307, 308].includes(response.status)) break;
    const location = response.headers.get('location');
    await response.body?.cancel();
    if (!location) throw new Error('Redirection sans destination.');
    url = new URL(location, url).href;
    if (new URL(url).protocol !== 'https:') throw new Error('Redirection non HTTPS.');
  }
  if (!response.ok || !response.body) throw new Error('Téléchargement refusé, HTTP ' + response.status);
  const mimeType = (response.headers.get('content-type') || '').split(';')[0];
  if (!mimeType.startsWith(asset.kind + '/')) { await response.body.cancel(); throw new Error('Réponse non média : ' + mimeType); }
  if (Number(response.headers.get('content-length') || 0) > maxBytes) { await response.body.cancel(); throw new Error('Média trop volumineux.'); }
  const temporary = destination + '.part';
  const file = await open(temporary, 'wx');
  let bytes = 0;
  try {
    for await (const chunk of response.body) {
      bytes += chunk.length;
      if (bytes > maxBytes) throw new Error('Limite de téléchargement dépassée.');
      let offset = 0;
      while (offset < chunk.length) offset += (await file.write(chunk, offset, chunk.length - offset)).bytesWritten;
    }
    if (!bytes) throw new Error('Fichier vide.');
    await file.close();
    await rename(temporary, destination);
    return { bytes, mimeType, retrievedAt: new Date().toISOString(), acquisitionRoute: 'observed_public_url' };
  } catch (error) {
    await file.close().catch(() => {});
    await rm(temporary, { force: true });
    throw error;
  }
}

function milliseconds(value) {
  const match = /^(\d{2}):(\d{2}):(\d{2})[,.](\d{3})$/.exec(value);
  if (!match || +match[2] > 59 || +match[3] > 59) throw new Error('Timecode SRT invalide.');
  return ((+match[1] * 60 + +match[2]) * 60 + +match[3]) * 1000 + +match[4];
}

export function parseSrt(text) {
  return text.replace(/\uFEFF/g, '').trim().split(/\r?\n\s*\r?\n/).map((block, index) => {
    const lines = block.split(/\r?\n/);
    const timing = lines.findIndex(line => line.includes(' --> '));
    if (timing < 0) throw new Error('Bloc SRT sans bornes : ' + (index + 1));
    const [start, end] = lines[timing].split(' --> ');
    const startMs = milliseconds(start.trim()), endMs = milliseconds(end.trim());
    if (endMs <= startMs) throw new Error('Bornes SRT inversées.');
    return { id: index + 1, startMs, endMs, text: lines.slice(timing + 1).join(' ') };
  });
}

export function planCuts(cues, query, { beforeMs = 250, afterMs = 350, durationMs, fps } = {}) {
  if (![beforeMs, afterMs].every(value => Number.isFinite(value) && value >= 0 && value <= 10000)) throw new Error('Marges entre 0 et 10000 ms requises.');
  if (fps !== undefined && (!Number.isFinite(fps) || fps <= 0 || fps > 240)) throw new Error('Cadence source invalide.');
  const normalize = text => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
  const needle = normalize(query.trim());
  if (!needle) throw new Error('Expression de recherche vide.');
  return cues.filter(cue => normalize(cue.text).includes(needle)).map(cue => {
    const requestedStartMs = Math.max(0, cue.startMs - beforeMs);
    const requestedEndMs = Math.min(durationMs ?? Infinity, cue.endMs + afterMs);
    const startMs = fps ? Math.floor(requestedStartMs * fps / 1000) * 1000 / fps : requestedStartMs;
    const endMs = fps ? Math.min(durationMs ?? Infinity, Math.ceil(requestedEndMs * fps / 1000) * 1000 / fps) : requestedEndMs;
    if (endMs <= startMs) throw new Error('Sous-titre hors de la durée source.');
    return { cueId: cue.id, startMs, endMs, requestedStartMs, requestedEndMs, ...(fps ? { sourceFps: fps } : {}), text: cue.text, basis: 'subtitle_file', reviewStatus: 'visual_and_audio_review_required' };
  });
}
