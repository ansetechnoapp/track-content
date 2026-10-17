import { BROLL_SEARCH_SITES } from './broll-search.mjs';

export const BROLL_HOSTS = Object.freeze({ pexels: 'www.pexels.com', pixabay: 'pixabay.com', mixkit: 'mixkit.co', coverr: 'coverr.co', openverse: 'openverse.org' });

export function requireBrollSite(value) {
  const site = String(value || '').trim().toLowerCase();
  if (!BROLL_SEARCH_SITES.includes(site)) throw new Error(`Source B-roll inconnue. Sources : ${BROLL_SEARCH_SITES.join(', ')}.`);
  return site;
}

export function brollPageKind(site, address) {
  const url = new URL(address);
  if (url.hostname !== BROLL_HOSTS[site]) return 'other';
  const p = url.pathname;
  if (site === 'pexels') return /\/search\/videos\//u.test(p) ? 'search' : /\/video\//u.test(p) ? 'asset' : 'other';
  if (site === 'pixabay') return /\/videos\/search\//u.test(p) ? 'search' : /^\/(?:[a-z-]+\/)?videos\/.+-\d+\/?$/u.test(p) ? 'asset' : 'other';
  if (site === 'mixkit') return /^\/free-stock-video\/.+-\d+\/$/u.test(p) ? 'asset' : p.startsWith('/free-stock-video/') ? 'search' : 'other';
  if (site === 'coverr') return /^\/s(?:\/|$)/u.test(p) ? 'search' : p.startsWith('/videos/') ? 'asset' : 'other';
  return /\/image\/[a-f0-9-]{36}\/?$/u.test(p) ? 'asset' : /\/search(?:\/image)?\/?$/u.test(p) ? 'search' : 'other';
}

export function classifyBrollPage(page) {
  const title = String(page.title || '').trim();
  const body = String(page.body_text ?? page.body ?? '').slice(0, 3500);
  let pathname = '';
  try { pathname = new URL(page.url).pathname; } catch { /* Invalid URL remains unconfirmed. */ }
  if (page.challenge_gate || /^(?:un instant|just a moment|checking your browser|attention required|security verification)/iu.test(title)
      || /(?:vérification de sécurité en cours|verify (?:that )?you are human|checking if the site connection is secure)/iu.test(body.slice(0, 700))) {
    return { status: 'challenge', human_action: 'captcha', message: 'Résoudre le CAPTCHA dans cet onglet du navigateur intégré, puis reprendre la lecture du même target_id.' };
  }
  if (/^(?:404\b|page not found|not found\b)/iu.test(title) || /^\s*(?:404\b|page not found|page does not exist)/iu.test(body)) {
    return { status: 'not_found', message: 'La page est introuvable; reprendre le formulaire de recherche du site.' };
  }
  if (/\/(?:login|log-in|signin|sign-in|auth)(?:\/|$)/iu.test(pathname) || /^(?:sign in|log in|login|connexion)(?:\s|$)/iu.test(title)
      || page.login_gate) {
    return { status: 'login_required', human_action: 'login', message: 'Se connecter dans cet onglet du navigateur intégré, puis reprendre la lecture du même target_id.' };
  }
  if (page.ready && page.ready !== 'complete' || (!title && !body.trim())) return { status: 'loading', message: 'La page charge encore.' };
  if (/^(?:privacy error|this site can.t be reached|ce site est inaccessible)/iu.test(title)) return { status: 'network_error', message: 'Le navigateur affiche une erreur réseau.' };
  return { status: 'loaded', message: null };
}

// Only public page content is read. No cookies, storage, request headers or credentials.
function readContext(site, expectedHost) {
  const clean = (value, max = 300) => String(value || '').replace(/\s+/gu, ' ').trim().slice(0, max);
  const safeUrl = (value) => {
    if (!value) return null;
    try {
      const url = new URL(value, location.href);
      if (!['https:', 'http:'].includes(url.protocol) || url.username || url.password) return null;
      if ([...url.searchParams.keys()].some(k => /token|secret|api.?key|signature|credential|password|__cf_chl/iu.test(k))) return null;
      return url.href;
    } catch { return null; }
  };
  const visible = (element) => !!element && !!element.getClientRects().length && getComputedStyle(element).visibility !== 'hidden' && getComputedStyle(element).display !== 'none';
  const body = (document.body?.innerText || '').slice(0, 3500);
  const controls = [...document.querySelectorAll('button, select, a[download], input[type="search"], [role="button"]')].filter(visible).map(element => {
    const text = clean(element.getAttribute('aria-label') || element.innerText || element.getAttribute('title') || element.getAttribute('placeholder'), 160);
    const tag = element.tagName.toLowerCase();
    return {
      tag, name: text || null, id: element.id || null, test_id: element.getAttribute('data-testid'),
      field: element.getAttribute('name'), disabled: !!element.disabled || element.getAttribute('aria-disabled') === 'true',
      ...(tag === 'select' ? { value: element.value, options: [...element.options].slice(0, 30).map(o => ({ label: clean(o.text), value: o.value, selected: o.selected })) } : {}),
      ...(element.type === 'search' ? { value: element.value } : {}),
      ...(element.tagName === 'A' ? { url: safeUrl(element.href) } : {}),
    };
  }).filter(c => c.tag === 'select' || c.value !== undefined || /download|télécharger|filter|filtr|resolution|résolution|orientation|duration|durée|next|suivant|more|plus|apply|appliquer|trier|sort|4k|horizontal|vertical|landscape|portrait|\bhd\b/iu.test(c.name || '')).slice(0, 40);
  const dialogs = [...document.querySelectorAll('[role="dialog"], dialog[open]')].filter(visible).slice(0, 3).map(e => ({ text: clean(e.innerText, 500), buttons: [...e.querySelectorAll('button')].filter(visible).slice(0, 8).map(b => clean(b.innerText || b.getAttribute('aria-label'), 100)) }));
  return {
    site, expectedHost, clean, safeUrl, visible,
    context: {
      site, url: safeUrl(location.href), title: document.title, ready: document.readyState,
      heading: clean(document.querySelector('h1')?.innerText || document.title),
      body_text: body,
      challenge_gate: [...document.querySelectorAll('#challenge-form, #cf-challenge-running, .cf-browser-verification')].some(visible),
      login_gate: [...document.querySelectorAll('main input[type="password"]')].some(visible) && !document.querySelector('video, [itemtype$="VideoObject"], .image-link'),
      controls, dialogs,
      scroll: { x: scrollX, y: scrollY, viewport_height: innerHeight, document_height: document.scrollingElement?.scrollHeight || 0 },
    },
  };
}

export function brollPagePrelude(site) {
  const source = requireBrollSite(site);
  return `const {site,expectedHost,clean,safeUrl,visible,context}=(${readContext.toString()})(${JSON.stringify(source)},${JSON.stringify(BROLL_HOSTS[source])});`;
}

export function brollContextExpression(site) {
  return `(() => {${brollPagePrelude(site)} return context;})()`;
}
