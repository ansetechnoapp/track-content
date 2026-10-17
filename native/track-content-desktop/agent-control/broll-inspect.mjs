import { brollPagePrelude, requireBrollSite } from './broll-page.mjs';

function inspectAsset() {
  const mediaHosts = {
    pexels: ['videos.pexels.com', 'images.pexels.com'],
    pixabay: ['cdn.pixabay.com'], mixkit: ['assets.mixkit.co'],
    coverr: ['cdn.coverr.co'], openverse: ['api.openverse.org'],
  };
  const number = value => { const n = Number(typeof value === 'object' ? value?.value : value); return Number.isFinite(n) && n > 0 ? n : null; };
  const seconds = value => {
    if (typeof value === 'number') return number(value);
    const m = /^PT(?:(\d+(?:\.\d+)?)H)?(?:(\d+(?:\.\d+)?)M)?(?:(\d+(?:\.\d+)?)S)?$/iu.exec(value || '');
    return m ? (+m[1] || 0) * 3600 + (+m[2] || 0) * 60 + (+m[3] || 0) : null;
  };
  const structured = [];
  let malformed = 0;
  const walk = (value, depth = 0) => {
    if (depth > 8 || structured.length >= 100 || !value || typeof value !== 'object') return;
    if (Array.isArray(value)) { value.slice(0, 100).forEach(v => walk(v, depth + 1)); return; }
    const types = Array.isArray(value['@type']) ? value['@type'] : [value['@type']];
    if (types.some(t => ['VideoObject', 'ImageObject'].includes(t))) structured.push(value);
    if (value['@graph']) walk(value['@graph'], depth + 1);
    if (value.mainEntity) walk(value.mainEntity, depth + 1);
    if (value.video) walk(value.video, depth + 1);
  };
  for (const script of [...document.querySelectorAll('script[type="application/ld+json"]')].slice(0, 20)) {
    if (script.textContent.length > 2 * 1024 * 1024) continue;
    try { walk(JSON.parse(script.textContent)); } catch { malformed++; }
  }
  const canonical = safeUrl(document.querySelector('link[rel="canonical"]')?.href) || context.url;
  const identity = new URL(canonical).pathname.split('/').filter(Boolean).at(-1);
  const score = item => {
    const page = item.url || item.acquireLicensePage || item.mainEntityOfPage?.['@id'] || item.mainEntityOfPage;
    let same = false;
    try { same = new URL(page, location.href).pathname === new URL(canonical).pathname; } catch { /* Optional schema URL. */ }
    return (same ? 10 : 0) + (String(item.contentUrl || '').includes(identity?.match(/\d+$/u)?.[0] || '\u0000') ? 3 : 0) + (item['@type'] === 'VideoObject' ? 1 : 0);
  };
  const primary = structured.sort((a,b)=>score(b)-score(a))[0] || {};
  const variants = [], seen = new Set();
  const add = (rawUrl, details) => {
    const url = safeUrl(rawUrl);
    if (!url || seen.has(url)) return;
    const parsed = new URL(url);
    if (!mediaHosts[site].includes(parsed.hostname)) return;
    if (site !== 'openverse' && !/\.(?:mp4|webm|mov|jpe?g|png|webp)$/iu.test(parsed.pathname)) return;
    seen.add(url);
    variants.push({ index: variants.length, url, ...details });
  };
  if (primary.contentUrl) add(primary.contentUrl, { observed_from: 'json_ld.contentUrl', role: 'player', width: number(primary.width), height: number(primary.height), duration_seconds: seconds(primary.duration), label: primary.encodingFormat || null });
  const ownedVideos = [...document.querySelectorAll('video')].filter(element => {
    const src = safeUrl(element.currentSrc || element.src || element.querySelector('source')?.src);
    return src && mediaHosts[site].includes(new URL(src).hostname) && !element.closest('[class*="related"], [class*="suggest"], [class*="recommend"]');
  });
  const mainVideo = ownedVideos.find(element => (element.currentSrc || element.src || element.querySelector('source')?.src) === primary.contentUrl) || ownedVideos[0];
  const media = (mainVideo ? [mainVideo] : []).map(element => {
    const src = safeUrl(element.currentSrc || element.src || element.querySelector('source')?.src);
    const own = src && mediaHosts[site].includes(new URL(src).hostname);
    if (!own) return null;
    add(src, { observed_from: 'video.currentSrc', role: 'player', width: number(element.videoWidth), height: number(element.videoHeight), duration_seconds: number(element.duration), label: null });
    for (const source of element.querySelectorAll('source[src]')) add(source.src, { observed_from: 'video.source', role: 'player', width: number(source.getAttribute('data-width')), height: number(source.getAttribute('data-height')), label: clean(source.getAttribute('label') || source.getAttribute('size') || source.type) || null });
    return { url: src, width: number(element.videoWidth), height: number(element.videoHeight), duration_seconds: number(element.duration), ready_state: element.readyState, error: element.error ? { code: element.error.code, message: clean(element.error.message) } : null, poster: safeUrl(element.poster) };
  }).filter(Boolean).slice(0, 8);
  const links = [...document.querySelectorAll('a[href]')];
  for (const anchor of links) {
    const href = safeUrl(anchor.href);
    if (!href) continue;
    const p = new URL(href).pathname;
    // Related thumbnails and video cards are not download variants of this asset.
    if (anchor.closest('article, [class*="related"], [class*="suggest"], [class*="recommend"]')) continue;
    if (!anchor.hasAttribute('download') && !/download|télécharger/iu.test(anchor.innerText || anchor.getAttribute('aria-label') || '')) continue;
    if (!/\.(?:mp4|webm|mov|jpe?g|png|webp)$/iu.test(p)) continue;
    const label = clean(anchor.innerText || anchor.getAttribute('aria-label'));
    const dimensions = /\b(\d{3,5})\s*[x×]\s*(\d{3,5})\b/u.exec(label);
    add(href, { observed_from: 'download_link', role: 'download', label: label || null, width: dimensions ? +dimensions[1] : null, height: dimensions ? +dimensions[2] : null });
  }
  const author = primary.author || primary.creator;
  const people = Array.isArray(author) ? author : author ? [author] : [];
  const creator = people.map(person => ({ name: clean(typeof person === 'string' ? person : person.name), url: typeof person === 'object' ? safeUrl(person.url) : null })).filter(p=>p.name);
  const meta = key => document.querySelector(`meta[property="${key}"]`)?.content || document.querySelector(`meta[name="${key}"]`)?.content;
  const tags = Array.isArray(primary.keywords) ? primary.keywords : String(primary.keywords || '').split(',');
  const actions = links.filter(visible).filter(a=>/download|télécharger/iu.test(a.innerText || a.getAttribute('aria-label') || '')).slice(0, 12).map(a=>({name:clean(a.innerText || a.getAttribute('aria-label')),url:safeUrl(a.href)}));
  return {
    ...context,
    canonical_url: canonical,
    asset: {
      title: clean(primary.name || context.heading || meta('og:title')),
      description: clean(primary.description || meta('og:description'), 1000),
      creator, width: number(primary.width) || media[0]?.width || null,
      height: number(primary.height) || media[0]?.height || null,
      duration_seconds: seconds(primary.duration) || media[0]?.duration_seconds || null,
      metadata_basis: Object.keys(primary).length ? 'json_ld' : 'page_dom',
      thumbnail: safeUrl(Array.isArray(primary.thumbnailUrl) ? primary.thumbnailUrl[0] : primary.thumbnailUrl || meta('og:image')),
      tags: tags.map(t=>clean(t,80)).filter(Boolean).slice(0,30),
    },
    variants, playback: media, download_actions: actions, malformed_json_ld: malformed,
  };
}

export function brollInspectExpression(site) {
  const provider = requireBrollSite(site);
  return `(() => {${brollPagePrelude(provider)} return (${inspectAsset.toString()})();})()`;
}
