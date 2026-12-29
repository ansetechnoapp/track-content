import { mkdir, readFile, realpath, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { confinedPath } from './media-research-core.mjs';

const repo = fileURLToPath(new URL('../', import.meta.url));
const API = 'https://api.openverse.org/v1/images/';
const UA = 'TrackContentDesktop/0.1 (local-editorial-research; non-commercial-indexing)';
const TERMS = 'https://github.com/WordPress/openverse/blob/main/documentation/terms_of_service.md';
const LICENSES = Object.freeze({ cc0: 'CC0', pdm: 'Public Domain Mark', by: 'CC BY', 'by-sa': 'CC BY-SA' });
const EXTENSIONS = new Set(['jpg', 'jpeg', 'png', 'webp']);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function projectLocalDate() {
  const parts = Object.fromEntries(new Intl.DateTimeFormat('en-CA', {
    timeZone: 'Africa/Porto-Novo', year: 'numeric', month: '2-digit', day: '2-digit',
  }).formatToParts(new Date()).map(part => [part.type, part.value]));
  return `${parts.year}-${parts.month}-${parts.day}`;
}

function optionsFrom(args) {
  const options = {};
  const accepted = new Set(['--query', '--license', '--limit', '--pick', '--manifest']);
  for (let i = 0; i < args.length; i++) {
    const flag = args[i];
    if (flag === '--help' || flag === '-h') return { help: true };
    if (flag === '--append') { options.append = true; continue; }
    if (!accepted.has(flag) || !args[i + 1] || args[i + 1].startsWith('--')) throw new Error(`Option invalide ou sans valeur : ${flag}`);
    if (options[flag]) throw new Error(`Option répétée : ${flag}`);
    options[flag] = args[++i].trim();
  }
  return options;
}

function normalizeLicenses(value = 'cc0,pdm') {
  const licenses = [...new Set(value.split(',').map(item => item.trim().toLowerCase()).filter(Boolean))];
  if (!licenses.length || licenses.some(item => !Object.hasOwn(LICENSES, item))) {
    throw new Error('Licences admises : cc0,pdm,by,by-sa. Les licences NC/ND sont volontairement exclues.');
  }
  return licenses.join(',');
}

export function buildSearchUrl(query, licenses = 'cc0,pdm', limit = 8) {
  const cleanQuery = String(query || '').trim();
  if (!cleanQuery || cleanQuery.length > 300) throw new Error('Une recherche de 1 à 300 caractères est requise.');
  const pageSize = Number(limit);
  if (!Number.isInteger(pageSize) || pageSize < 1 || pageSize > 20) throw new Error('La limite doit être un entier de 1 à 20.');
  const url = new URL(API);
  url.searchParams.set('q', cleanQuery);
  url.searchParams.set('license', normalizeLicenses(licenses));
  url.searchParams.set('extension', 'jpg,png,webp');
  url.searchParams.set('page_size', String(pageSize));
  url.searchParams.set('filter_dead', 'true');
  url.searchParams.set('mature', 'false');
  return url;
}

export function toOpenverseAsset(item, { checkedAt = projectLocalDate() } = {}) {
  const id = String(item?.id || '').toLowerCase();
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id)) throw new Error('Identifiant Openverse invalide.');
  const licenseCode = String(item.license || '').toLowerCase();
  if (!Object.hasOwn(LICENSES, licenseCode)) throw new Error('Licence Openverse hors filtre autorisé.');
  const licenseUrl = new URL(item.license_url);
  if (licenseUrl.protocol !== 'https:' || licenseUrl.hostname !== 'creativecommons.org' || licenseUrl.search) throw new Error('Lien de licence Openverse invalide.');
  const sourceUrl = new URL(item.foreign_landing_url);
  if (sourceUrl.protocol !== 'https:' || sourceUrl.username || sourceUrl.password || sourceUrl.search) throw new Error('Page source Openverse invalide.');
  const originalUrl = new URL(item.url);
  const extension = String(item.filetype || path.extname(originalUrl.pathname).slice(1)).toLowerCase();
  if (!EXTENSIONS.has(extension)) throw new Error('Format image non pris en charge : ' + extension);
  const version = String(item.license_version || '').trim();
  return {
    id: `openverse-${id}`,
    mediaId: id,
    provider: 'openverse',
    kind: 'image',
    title: String(item.title || 'Image sans titre').trim(),
    creator: String(item.creator || 'Auteur non précisé par Openverse').trim(),
    creatorUrl: item.creator_url || null,
    sourceUrl: sourceUrl.href,
    openverseDetailUrl: item.detail_url || `https://api.openverse.org/v1/images/${id}/`,
    downloadUrl: `https://api.openverse.org/v1/images/${id}/thumb/?full_size=true`,
    licenseCode,
    licenseName: `${LICENSES[licenseCode]}${version ? ` ${version}` : ''}`,
    licenseUrl: licenseUrl.href,
    licenseCheckedAt: checkedAt,
    licenseMetadataObservedAt: checkedAt,
    licenseVerificationBasis: 'Métadonnées Openverse uniquement; vérifier la page source et les droits de tiers avant usage.',
    urlObservedAt: checkedAt,
    attribution: String(item.attribution || '').trim(),
    originalProvider: String(item.provider || item.source || '').trim(),
    width: Number.isFinite(item.width) ? item.width : null,
    height: Number.isFinite(item.height) ? item.height : null,
    usage: 'production_candidate',
    rightsStatus: 'unreviewed',
    localPath: `media/${id}.${extension === 'jpeg' ? 'jpg' : extension}`,
  };
}

async function searchOpenverse(url) {
  let response = null;
  for (let attempt = 0; attempt < 3; attempt++) {
    response = await fetch(url, {
      headers: { Accept: 'application/json', 'User-Agent': UA },
      signal: AbortSignal.timeout(30000),
    });
    if (response.status === 429 || response.status >= 500) {
      const retry = Number(response.headers.get('retry-after') || 0);
      if (attempt < 2) {
        const waitMs = Number.isFinite(retry) && retry > 0 ? Math.min(12_000, retry * 1000) : 1_200 * (attempt + 1);
        await sleep(waitMs);
        continue;
      }
      if (response.status === 429) {
        throw new Error(`Openverse limite temporairement les recherches (HTTP 429). Réessayer${retry ? ` après ${retry} s` : ' plus tard'}.`);
      }
    }
    break;
  }
  if (!response?.ok) throw new Error(`Recherche Openverse impossible (HTTP ${response?.status ?? 'réseau'}).`);
  const result = await response.json();
  const candidates = [];
  let skippedCandidates = 0;
  for (const item of result.results || []) {
    if (item.mature === true || !Object.hasOwn(LICENSES, String(item.license || '').toLowerCase())) continue;
    try { candidates.push(toOpenverseAsset(item)); }
    catch { skippedCandidates++; }
  }
  return {
    resultCount: result.result_count ?? null,
    skippedCandidates,
    candidates,
  };
}

function printHelp() {
  console.log('Recherche d’images ouvertes Openverse (aucune clé requise).\n');
  console.log('  node tools/openverse-image-search.mjs --query "montagnes au lever du soleil" [--license cc0,pdm] [--limit 8]');
  console.log('  node tools/openverse-image-search.mjs --query "..." --pick <uuid> --manifest work/media-research-tests/openverse.json [--append]');
  console.log('Puis : pnpm run video:media-research --manifest <manifeste> --local-project-id <folderId> --acquire');
}

async function main() {
  const options = optionsFrom(process.argv.slice(2));
  if (options.help) return printHelp();
  if (!options['--query']) throw new Error('Utilisation : --query <termes> [--license cc0,pdm] [--limit 8] [--pick <uuid> --manifest <chemin>] [--append].');
  const url = buildSearchUrl(options['--query'], options['--license'] || 'cc0,pdm', options['--limit'] || 8);
  const search = await searchOpenverse(url);
  if (!options['--pick']) {
    if (options['--manifest']) throw new Error('--manifest nécessite --pick; un manifeste ne doit contenir que les médias choisis.');
    console.log(JSON.stringify({
      provider: 'openverse', authentication: 'anonymous', query: options['--query'],
      licenseFilter: url.searchParams.get('license'), resultCount: search.resultCount,
      skippedCandidates: search.skippedCandidates,
      termsUrl: TERMS,
      warnings: ['Openverse ne garantit pas l’exactitude des licences : vérifier la source originale.', 'Ses conditions réservent la possibilité de frais pour les usages commerciaux ou intensifs; vérifier les conditions à jour avant un usage commercial régulier.'],
      candidates: search.candidates.map(({ downloadUrl, ...candidate }) => candidate),
    }, null, 2));
    return;
  }
  if (!options['--manifest']) throw new Error('--manifest est requis avec --pick.');
  const picked = search.candidates.find(asset => asset.mediaId === options['--pick'].toLowerCase());
  if (!picked) throw new Error('Cet identifiant ne figure pas dans la page de résultats actuelle; relancer la recherche puis sélectionner un identifiant affiché.');
  const manifestPath = confinedPath(repo, options['--manifest']);
  await mkdir(path.dirname(manifestPath), { recursive: true });
  confinedPath(repo, await realpath(path.dirname(manifestPath)));
  let existingAssets = [];
  if (options.append) {
    try {
      const prev = JSON.parse(await readFile(manifestPath, 'utf8'));
      if (Array.isArray(prev?.assets)) existingAssets = prev.assets;
    } catch {
      existingAssets = [];
    }
  }
  const assets = existingAssets.some((a) => a.id === picked.id)
    ? existingAssets
    : [...existingAssets, picked];
  const manifest = {
    format: 'track-content-media-acquisition-v1', schemaVersion: 1, scope: 'research',
    topic: options['--query'], researchDate: picked.licenseCheckedAt,
    sourceSearch: { provider: 'openverse', authentication: 'anonymous', licenseFilter: url.searchParams.get('license'), resultCount: search.resultCount, termsUrl: TERMS },
    assets, transcripts: [],
  };
  await writeFile(manifestPath, JSON.stringify(manifest, null, 2), options.append ? 'utf8' : { flag: 'wx' });
  console.log(JSON.stringify({
    manifest: path.relative(repo, manifestPath).replaceAll('\\', '/'),
    selected: { id: picked.id, title: picked.title, creator: picked.creator, licenseName: picked.licenseName, sourceUrl: picked.sourceUrl, attribution: picked.attribution },
  }, null, 2));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
}
