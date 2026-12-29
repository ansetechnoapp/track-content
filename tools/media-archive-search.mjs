#!/usr/bin/env node
/**
 * Recherche multi-archives sans clé API ni navigateur externe (budget zéro · durci fin 2026).
 * - User-Agent + Api-User-Agent conformes Wikimedia 2026
 * - Backoff exponentiel respectant `Retry-After` sur HTTP 429/403/5xx
 * - Temporisation douce (180 ms) sur les boucles N+1 Internet Archive / Met Museum
 */
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { confinedPath, inferMediaExtension } from './media-research-core.mjs';
import { prepareSvgSource } from './svg-asset-prepare.mjs';

const REPO_ROOT = fileURLToPath(new URL('../', import.meta.url));
const UA = 'TrackContentDesktop/0.1 (local-editorial-research; non-commercial-indexing)';
const ALLOWED_WM_LICENSE = /^(?:cc0|public domain|pd-|cc[- ]by(?:\s|$|-sa))/iu;
const FORBIDDEN_LICENSE = /\b(?:nc|nd|non-commercial|no-deriv|fair use|copyrighted|all rights reserved)\b/iu;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function todayDate() {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat('en-CA', {
      timeZone: 'Africa/Porto-Novo',
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
    })
      .formatToParts(new Date())
      .map((part) => [part.type, part.value]),
  );
  return `${parts.year}-${parts.month}-${parts.day}`;
}

function stripHtml(value) {
  return String(value || '')
    .replace(/<[^>]+>/gu, ' ')
    .replace(/\s+/gu, ' ')
    .trim();
}

function slugify(value) {
  return (
    String(value || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/gu, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/gu, '-')
      .replace(/^-+|-+$/gu, '')
      .slice(0, 64) || 'asset'
  );
}

function retryDelayMs(response, attempt) {
  const raw = response?.headers?.get('retry-after');
  if (raw) {
    const sec = Number(raw.trim());
    if (Number.isFinite(sec) && sec > 0) {
      return Math.min(15_000, Math.round(sec * 1000));
    }
    const dateMs = Date.parse(raw);
    if (Number.isFinite(dateMs)) {
      return Math.min(15_000, Math.max(500, dateMs - Date.now()));
    }
  }
  return Math.min(8_000, 900 * (attempt + 1) * (attempt + 1));
}

async function fetchJson(url, headers = {}) {
  let lastErr = null;
  const parsed = new URL(url);
  const isWikimedia =
    parsed.hostname.endsWith('wikimedia.org') || parsed.hostname.endsWith('wikipedia.org');
  const mergedHeaders = {
    'User-Agent': UA,
    ...(isWikimedia ? { 'Api-User-Agent': UA } : {}),
    Accept: 'application/json',
    ...headers,
  };
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const response = await fetch(url, {
        headers: mergedHeaders,
        signal: AbortSignal.timeout(20_000),
      });
      if (response.status === 429 || response.status === 403 || response.status >= 500) {
        const body = await response.text().catch(() => '');
        lastErr = new Error(`HTTP ${response.status} sur ${url}: ${body.slice(0, 180)}`);
        if (attempt < 2) {
          await sleep(retryDelayMs(response, attempt));
          continue;
        }
        throw lastErr;
      }
      if (!response.ok) {
        const body = await response.text().catch(() => '');
        throw new Error(`HTTP ${response.status} sur ${url}: ${body.slice(0, 180)}`);
      }
      return await response.json();
    } catch (err) {
      lastErr = err;
      if (attempt < 2) {
        await sleep(750 * (attempt + 1));
        continue;
      }
    }
  }
  throw lastErr;
}

function isReusableLicense(licenseName) {
  const clean = String(licenseName || '').trim();
  if (!clean || FORBIDDEN_LICENSE.test(clean)) return false;
  return ALLOWED_WM_LICENSE.test(clean);
}

export async function searchWikimedia(query, { kind = 'image', limit = 8 } = {}) {
  const fileFilter =
    kind === 'video' ? 'filetype:video' : kind === 'svg' ? 'filetype:drawing' : 'filetype:bitmap';
  const url = new URL('https://commons.wikimedia.org/w/api.php');
  url.searchParams.set('action', 'query');
  url.searchParams.set('format', 'json');
  url.searchParams.set('generator', 'search');
  url.searchParams.set('gsrnamespace', '6');
  url.searchParams.set('gsrsearch', `${query} ${fileFilter}`);
  url.searchParams.set('gsrlimit', String(Math.min(limit * 2, 20)));
  url.searchParams.set('prop', 'imageinfo');
  url.searchParams.set('iiprop', 'url|size|mime|extmetadata');
  url.searchParams.set('origin', '*');

  const payload = await fetchJson(url.href);
  const pages = Object.values(payload?.query?.pages || {});
  const checkedAt = todayDate();
  const items = [];
  for (const page of pages) {
    const info = page.imageinfo?.[0];
    if (!info?.url) continue;
    const meta = info.extmetadata || {};
    const licenseName = stripHtml(meta.LicenseShortName?.value || '');
    if (!isReusableLicense(licenseName)) continue;
    const rawLicenseUrl = stripHtml(meta.LicenseUrl?.value || '');
    const licenseUrl =
      rawLicenseUrl && rawLicenseUrl.startsWith('https://')
        ? rawLicenseUrl.split('?')[0]
        : 'https://commons.wikimedia.org/wiki/Commons:Licensing';
    const cleanDownloadUrl = info.url.split('?')[0];
    const fileSlug = encodeURIComponent(String(page.title || '').replace(/\s+/gu, '_'));
    items.push({
      id: `wikimedia-${page.pageid}`,
      mediaId: String(page.pageid),
      provider: 'wikimedia',
      kind: kind === 'video' ? 'video' : 'image',
      title: String(page.title || '').replace(/^File:/u, ''),
      creator: stripHtml(meta.Artist?.value || '') || 'Wikimedia Commons contributor',
      sourceUrl: `https://commons.wikimedia.org/wiki/${fileSlug}`,
      downloadUrl: cleanDownloadUrl,
      mime: info.mime || null,
      width: info.width || null,
      height: info.height || null,
      durationSeconds: info.duration || null,
      licenseName,
      licenseUrl,
      licenseCheckedAt: checkedAt,
      urlObservedAt: checkedAt,
      usage: 'production_candidate',
    });
    if (items.length >= limit) break;
  }
  return items;
}

export async function searchInternetArchive(query, { collection = '', limit = 8 } = {}) {
  const scope = collection ? `collection:(${collection}) AND ` : '';
  const searchUrl = new URL('https://archive.org/advancedsearch.php');
  searchUrl.searchParams.set(
    'q',
    `${scope}mediatype:(movies) AND licenseurl:(*publicdomain* OR *creativecommons*) AND (${query})`,
  );
  searchUrl.searchParams.append('fl[]', 'identifier');
  searchUrl.searchParams.append('fl[]', 'title');
  searchUrl.searchParams.append('fl[]', 'year');
  searchUrl.searchParams.append('fl[]', 'creator');
  searchUrl.searchParams.append('fl[]', 'licenseurl');
  searchUrl.searchParams.append('sort[]', 'downloads desc');
  searchUrl.searchParams.set('rows', String(Math.min(limit * 3, 25)));
  searchUrl.searchParams.set('page', '1');
  searchUrl.searchParams.set('output', 'json');

  const payload = await fetchJson(searchUrl.href);
  const docs = payload?.response?.docs || [];
  const checkedAt = todayDate();
  const items = [];
  for (let i = 0; i < docs.length; i++) {
    const doc = docs[i];
    if (!doc.identifier) continue;
    if (i > 0) await sleep(180);
    const meta = await fetchJson(`https://archive.org/metadata/${encodeURIComponent(doc.identifier)}`);
    const rawLicense = String(meta.metadata?.licenseurl || doc.licenseurl || '').trim();
    const licenseUrl = rawLicense.startsWith('http://')
      ? rawLicense.replace(/^http:\/\//u, 'https://')
      : rawLicense;
    const isOpen =
      /creativecommons\.org\/(?:(?:licenses\/)?publicdomain|licenses\/by(?:-sa)?\/)/iu.test(licenseUrl) ||
      /public\s*domain/iu.test(String(meta.metadata?.rights || ''));
    if (!isOpen) continue;
    const mp4 = (meta.files || [])
      .filter((f) => /\.mp4$/iu.test(f.name || '') && !/_512kb\.mp4$/iu.test(f.name || ''))
      .sort((a, b) => Number(a.size || 0) - Number(b.size || 0))[0];
    if (!mp4) continue;
    items.push({
      id: `ia-${slugify(doc.identifier)}`,
      mediaId: doc.identifier,
      provider: 'internet-archive',
      kind: 'video',
      title: String(doc.title || doc.identifier),
      creator: String(meta.metadata?.creator || doc.creator || 'Internet Archive'),
      year: doc.year || null,
      sourceUrl: `https://archive.org/details/${encodeURIComponent(doc.identifier)}`,
      downloadUrl: `https://archive.org/download/${encodeURIComponent(doc.identifier)}/${encodeURIComponent(mp4.name)}`,
      width: Number(mp4.width || 0) || null,
      height: Number(mp4.height || 0) || null,
      durationSeconds: Number(mp4.length || 0) || null,
      bytes: Number(mp4.size || 0) || null,
      licenseName: /publicdomain/iu.test(licenseUrl) ? 'Public Domain' : 'Creative Commons (vérifier fiche)',
      licenseUrl: licenseUrl.split('?')[0] || 'https://archive.org/about/terms.php',
      licenseCheckedAt: checkedAt,
      urlObservedAt: checkedAt,
      usage: 'production_candidate',
    });
    if (items.length >= limit) break;
  }
  return items;
}

export async function searchNasa(query, { kind = 'video', limit = 8 } = {}) {
  const mediaType = kind === 'image' ? 'image' : 'video';
  const url = new URL('https://images-api.nasa.gov/search');
  url.searchParams.set('q', query);
  url.searchParams.set('media_type', mediaType);
  url.searchParams.set('page_size', String(limit));

  const payload = await fetchJson(url.href);
  const rawItems = payload?.collection?.items || [];
  const checkedAt = todayDate();
  const items = [];
  for (const entry of rawItems.slice(0, limit)) {
    const data = entry.data?.[0];
    if (!data?.nasa_id) continue;
    let downloadUrl = null;
    if (mediaType === 'video' && entry.href) {
      const assets = await fetchJson(entry.href.replace(/^http:\/\//u, 'https://'));
      const mp4s = (assets || []).filter((u) => typeof u === 'string' && u.endsWith('.mp4'));
      const preferred =
        mp4s.find((u) => u.endsWith('~medium.mp4')) ||
        mp4s.find((u) => u.endsWith('~large.mp4')) ||
        mp4s[0];
      downloadUrl = preferred ? preferred.replace(/^http:\/\//u, 'https://') : null;
    } else {
      const preview = entry.links?.find((l) => l.rel === 'preview')?.href;
      downloadUrl = preview ? preview.replace(/^http:\/\//u, 'https://').replace('~thumb.jpg', '~medium.jpg') : null;
    }
    if (!downloadUrl) continue;
    items.push({
      id: `nasa-${slugify(data.nasa_id)}`,
      mediaId: data.nasa_id,
      provider: 'nasa',
      kind: mediaType,
      title: String(data.title || data.nasa_id),
      creator: String(data.center || 'NASA'),
      sourceUrl: `https://images.nasa.gov/details/${encodeURIComponent(data.nasa_id)}`,
      downloadUrl,
      licenseName: 'NASA Public Domain (No copyright)',
      licenseUrl: 'https://www.nasa.gov/nasa-brand-center/images-and-media/',
      licenseCheckedAt: checkedAt,
      urlObservedAt: checkedAt,
      usage: 'production_candidate',
    });
  }
  return items;
}

export async function searchMetMuseum(query, { limit = 8 } = {}) {
  const searchUrl = new URL('https://collectionapi.metmuseum.org/public/collection/v1.1/search');
  searchUrl.searchParams.set('hasImages', 'true');
  searchUrl.searchParams.set('isPublicDomain', 'true');
  searchUrl.searchParams.set('q', query);
  const search = await fetchJson(searchUrl.href);
  const ids = (search?.objectIDs || []).slice(0, limit * 2);
  const checkedAt = todayDate();
  const items = [];
  for (let i = 0; i < ids.length; i++) {
    const id = ids[i];
    if (i > 0) await sleep(180);
    const obj = await fetchJson(`https://collectionapi.metmuseum.org/public/collection/v1/objects/${id}`);
    if (!obj?.isPublicDomain || !obj?.primaryImageSmall) continue;
    items.push({
      id: `met-${id}`,
      mediaId: String(id),
      provider: 'met-museum',
      kind: 'image',
      title: String(obj.title || `Met Object ${id}`),
      creator: String(obj.artistDisplayName || obj.culture || 'The Metropolitan Museum of Art'),
      sourceUrl: String(obj.objectURL || `https://www.metmuseum.org/art/collection/search/${id}`).split('?')[0],
      downloadUrl: obj.primaryImage || obj.primaryImageSmall,
      licenseName: 'CC0 1.0 Public Domain',
      licenseUrl: 'https://creativecommons.org/publicdomain/zero/1.0/',
      licenseCheckedAt: checkedAt,
      urlObservedAt: checkedAt,
      usage: 'production_candidate',
    });
    if (items.length >= limit) break;
  }
  return items;
}

export async function searchArtInstituteChicago(query, { limit = 8 } = {}) {
  const url = new URL('https://api.artic.edu/api/v1/artworks/search');
  url.searchParams.set('q', query);
  url.searchParams.set('query[term][is_public_domain]', 'true');
  url.searchParams.set('fields', 'id,title,image_id,artist_display,is_public_domain');
  url.searchParams.set('limit', String(limit));
  const payload = await fetchJson(url.href, { 'AIC-User-Agent': UA });
  const iiifBase = payload?.config?.iiif_url || 'https://www.artic.edu/iiif/2';
  const checkedAt = todayDate();
  return (payload?.data || [])
    .filter((entry) => entry.is_public_domain && entry.image_id)
    .map((entry) => ({
      id: `aic-${entry.id}`,
      mediaId: String(entry.id),
      provider: 'art-institute-chicago',
      kind: 'image',
      title: String(entry.title || `AIC ${entry.id}`),
      creator: String(entry.artist_display || 'Art Institute of Chicago').replace(/\s+/gu, ' ').trim(),
      sourceUrl: `https://www.artic.edu/artworks/${entry.id}`,
      downloadUrl: `${iiifBase}/${entry.image_id}/full/843,/0/default.jpg`,
      licenseName: 'CC0 1.0 Public Domain',
      licenseUrl: 'https://creativecommons.org/publicdomain/zero/1.0/',
      licenseCheckedAt: checkedAt,
      urlObservedAt: checkedAt,
      usage: 'production_candidate',
    }));
}

export async function searchIconify(query, { limit = 12 } = {}) {
  const url = new URL('https://api.iconify.design/search');
  url.searchParams.set('query', query);
  url.searchParams.set('limit', String(limit));
  const payload = await fetchJson(url.href);
  const collections = payload?.collections || {};
  return (payload?.icons || []).map((fullId) => {
    const [prefix, name] = fullId.split(':');
    const col = collections[prefix] || {};
    return {
      id: fullId,
      provider: 'iconify',
      kind: 'svg',
      prefix,
      name,
      collectionTitle: col.name || prefix,
      licenseName: col.license?.title || 'Open-source (voir collection)',
      licenseUrl: col.license?.url || null,
      downloadUrl: `https://api.iconify.design/${prefix}/${name}.svg`,
    };
  });
}

export async function searchWikipedia(query, { lang = 'fr', limit = 5 } = {}) {
  const base = `https://${lang}.wikipedia.org/w/api.php`;
  const url = new URL(base);
  url.searchParams.set('action', 'query');
  url.searchParams.set('list', 'search');
  url.searchParams.set('srsearch', query);
  url.searchParams.set('srlimit', String(limit));
  url.searchParams.set('format', 'json');
  const payload = await fetchJson(url.href);
  return (payload?.query?.search || []).map((entry) => ({
    id: `wp-${lang}-${entry.pageid}`,
    provider: 'wikipedia',
    lang,
    title: entry.title,
    snippet: stripHtml(entry.snippet),
    sourceUrl: `https://${lang}.wikipedia.org/wiki/${encodeURIComponent(entry.title.replace(/\s+/gu, '_'))}`,
  }));
}

export async function searchLibraryOfCongress(query, { kind = 'image', limit = 8 } = {}) {
  const collectionPath = kind === 'video' ? 'film-and-videos' : 'photos';
  const url = new URL(`https://www.loc.gov/${collectionPath}/`);
  url.searchParams.set('q', query);
  url.searchParams.set('fo', 'json');
  url.searchParams.set('c', String(Math.min(limit * 3, 25)));
  const payload = await fetchJson(url.href);
  const results = Array.isArray(payload?.results) ? payload.results : [];
  const checkedAt = todayDate();
  const items = [];
  for (const entry of results) {
    if (entry?.access_restricted) continue;
    const rightsText = [
      ...(Array.isArray(entry?.rights) ? entry.rights : [entry?.rights || '']),
      ...(Array.isArray(entry?.rights_advisory) ? entry.rights_advisory : [entry?.rights_advisory || '']),
    ].join(' ');
    const isFree = /no known restrictions|public domain|not restricted|cc0/iu.test(rightsText);
    if (!isFree || FORBIDDEN_LICENSE.test(rightsText)) continue;
    const rawId = String(entry?.id || '').replace(/\/+$/u, '').split('/').pop() || slugify(entry?.title);
    const sourceUrl = String(entry?.url || entry?.id || '').replace(/^http:\/\//u, 'https://').split('?')[0];
    if (!sourceUrl.startsWith('https://www.loc.gov/')) continue;
    let downloadUrl = null;
    if (kind === 'video') {
      const resources = Array.isArray(entry?.resources) ? entry.resources : [];
      for (const res of resources) {
        const files = Array.isArray(res?.files) ? res.files.flat() : [];
        const mp4 = files.find((f) => typeof f?.url === 'string' && /\.mp4$/iu.test(f.url));
        if (mp4?.url) {
          downloadUrl = mp4.url.replace(/^http:\/\//u, 'https://');
          break;
        }
      }
    } else {
      const imgs = Array.isArray(entry?.image_url) ? entry.image_url : [];
      const best = [...imgs]
        .filter((u) => typeof u === 'string' && /\.(?:jpg|jpeg|png)$/iu.test(u.split('#')[0].split('?')[0]))
        .pop();
      if (best) {
        downloadUrl = best.split('#')[0].split('?')[0].replace(/^http:\/\//u, 'https://');
      }
    }
    if (!downloadUrl) continue;
    const contributors = Array.isArray(entry?.contributor) ? entry.contributor.join(', ') : String(entry?.contributor || '');
    items.push({
      id: `loc-${slugify(rawId)}`,
      mediaId: rawId,
      provider: 'loc',
      kind: kind === 'video' ? 'video' : 'image',
      title: String(entry?.title || `Library of Congress ${rawId}`),
      creator: contributors || 'Library of Congress',
      sourceUrl,
      downloadUrl,
      mime: kind === 'video' ? 'video/mp4' : downloadUrl.toLowerCase().endsWith('.png') ? 'image/png' : 'image/jpeg',
      licenseName: 'Public Domain / No known restrictions (LOC)',
      licenseUrl: 'https://www.loc.gov/legal/',
      licenseCheckedAt: checkedAt,
      urlObservedAt: checkedAt,
      usage: 'production_candidate',
    });
    if (items.length >= limit) break;
  }
  return items;
}

function parseArgs(argv) {
  const opts = { limit: 8, kind: 'image', lang: 'fr', collection: '', append: false };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === '--help' || flag === '-h') return { help: true };
    if (flag === '--append') {
      opts.append = true;
      continue;
    }
    if (!flag.startsWith('--') || !argv[i + 1] || argv[i + 1].startsWith('--')) {
      throw new Error(`Option invalide : ${flag}`);
    }
    const key = flag.slice(2);
    opts[key] = argv[++i].trim();
  }
  opts.limit = Number(opts.limit);
  if (!Number.isInteger(opts.limit) || opts.limit < 1 || opts.limit > 25) {
    throw new Error('--limit doit être un entier entre 1 et 25.');
  }
  return opts;
}

export function toManifestAsset(item) {
  const ext = inferMediaExtension(item);
  return {
    id: item.id,
    title: item.title,
    creator: item.creator,
    sourceUrl: item.sourceUrl,
    downloadUrl: item.downloadUrl,
    licenseName: item.licenseName,
    licenseUrl: item.licenseUrl,
    licenseCheckedAt: item.licenseCheckedAt,
    urlObservedAt: item.urlObservedAt,
    kind: item.kind,
    provider: item.provider,
    usage: 'production_candidate',
    ...(item.mime ? { mime: item.mime } : {}),
    ...(item.width ? { width: item.width } : {}),
    ...(item.height ? { height: item.height } : {}),
    ...(item.durationSeconds ? { durationSeconds: item.durationSeconds } : {}),
    localPath: `assets/${item.id}${ext}`,
  };
}

export async function searchArchiveMedia({
  provider,
  query,
  kind = 'image',
  limit = 8,
  collection,
  lang,
}) {
  let items = [];
  switch (provider) {
    case 'wikimedia':
      items = await searchWikimedia(query, { kind, limit });
      break;
    case 'internet-archive':
      items = await searchInternetArchive(query, { collection, limit });
      break;
    case 'nasa':
      items = await searchNasa(query, { kind, limit });
      break;
    case 'met-museum':
      items = await searchMetMuseum(query, { limit });
      break;
    case 'art-institute-chicago':
      items = await searchArtInstituteChicago(query, { limit });
      break;
    case 'iconify':
      items = await searchIconify(query, { limit });
      break;
    case 'wikipedia':
      items = await searchWikipedia(query, { lang, limit });
      break;
    case 'loc':
      items = await searchLibraryOfCongress(query, { kind, limit });
      break;
    default:
      throw new Error(`Fournisseur inconnu : ${provider}`);
  }
  return { provider, query, kind, count: items.length, items };
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help || !opts.provider || !opts.query) {
    console.log(
      'Usage: node tools/media-archive-search.mjs --provider <wikimedia|internet-archive|nasa|met-museum|art-institute-chicago|iconify|wikipedia|loc> --query "..." [--kind image|video|svg] [--limit 8] [--pick <id1,id2>] [--manifest <path.json>] [--append] [--output-svg <file.svg>]',
    );
    if (!opts.help) process.exitCode = 1;
    return;
  }

  const { items } = await searchArchiveMedia({
    provider: opts.provider,
    query: opts.query,
    kind: opts.kind,
    limit: opts.limit,
    collection: opts.collection,
    lang: opts.lang,
  });

  let picked = null;
  if (opts.pick) {
    const tokens = opts.pick.split(',').map((t) => t.trim()).filter(Boolean);
    const pickedItems = tokens.map((token) => {
      const found = items.find((item) => item.id === token || item.mediaId === token)
        || (/^\d+$/u.test(token) ? items[Number(token)] : null);
      if (!found) throw new Error(`Élément introuvable pour --pick ${token}`);
      return found;
    });
    picked = pickedItems.length === 1 ? pickedItems[0] : pickedItems;

    if (opts.provider === 'iconify' && opts['output-svg']) {
      const target = pickedItems[0];
      const res = await fetch(target.downloadUrl, { headers: { 'User-Agent': UA }, signal: AbortSignal.timeout(15_000) });
      if (!res.ok) throw new Error(`Échec téléchargement SVG HTTP ${res.status}`);
      const rawSvg = await res.text();
      const prepared = prepareSvgSource(rawSvg);
      const outSvg = path.resolve(REPO_ROOT, opts['output-svg']);
      confinedPath(REPO_ROOT, opts['output-svg']);
      await mkdir(path.dirname(outSvg), { recursive: true });
      await writeFile(outSvg, `${prepared.svg}\n`, 'utf8');
      picked = { ...target, svgSavedTo: outSvg, sha256: prepared.sha256, viewBox: prepared.viewBox, layers: prepared.layers };
    } else if (opts.manifest) {
      for (const entry of pickedItems) {
        if (!entry.downloadUrl || !entry.licenseUrl) {
          throw new Error('Ce fournisseur ne produit pas de manifeste média téléchargeable.');
        }
      }
      const manifestAbs = confinedPath(REPO_ROOT, opts.manifest);
      await mkdir(path.dirname(manifestAbs), { recursive: true });
      let existingAssets = [];
      if (opts.append) {
        try {
          const prev = JSON.parse(await readFile(manifestAbs, 'utf8'));
          if (Array.isArray(prev?.assets)) existingAssets = prev.assets;
        } catch {
          existingAssets = [];
        }
      }
      const existingIds = new Set(existingAssets.map((a) => a.id));
      const newAssets = pickedItems.map(toManifestAsset).filter((a) => !existingIds.has(a.id));
      const manifest = {
        format: 'track-content-media-acquisition-v1',
        schemaVersion: 1,
        assets: [...existingAssets, ...newAssets],
      };
      await writeFile(manifestAbs, `${JSON.stringify(manifest, null, 2)}\n`, 'utf8');
      picked = Array.isArray(picked)
        ? picked.map((entry) => ({ ...entry, manifestSavedTo: manifestAbs }))
        : { ...picked, manifestSavedTo: manifestAbs };
    }
  }

  console.log(JSON.stringify({ schema_version: 1, provider: opts.provider, query: opts.query, count: items.length, items, ...(picked ? { picked } : {}) }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((err) => {
    console.error(err instanceof Error ? err.message : String(err));
    process.exitCode = 1;
  });
}
