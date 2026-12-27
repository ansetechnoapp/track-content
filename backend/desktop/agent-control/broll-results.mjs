import { BROLL_HOSTS, brollPagePrelude } from './broll-page.mjs';

export const BROLL_RESULT_HOSTS = BROLL_HOSTS;

export const BROLL_RESULT_SITES = Object.freeze(Object.keys(BROLL_RESULT_HOSTS));

export function brollResultsExpression(site, limit = 30, { freeOnly = false } = {}) {
  const provider = String(site || '').trim().toLowerCase();
  if (!BROLL_RESULT_HOSTS[provider]) {
    throw new Error(`La lecture des résultats du navigateur est prise en charge pour : ${BROLL_RESULT_SITES.join(', ')}.`);
  }
  if (!Number.isInteger(limit) || limit < 1 || limit > 50) {
    throw new Error('La limite de résultats doit être comprise entre 1 et 50.');
  }

  return `(() => {
    ${brollPagePrelude(provider)}
    const limit = ${limit};
    const freeOnly = ${freeOnly === true};
    const sponsoredPattern = /sponsored|istock|envato|shutterstock/i;
    const anchors = Array.from(document.querySelectorAll('a[href]'));
    const candidates = anchors.filter((anchor) => {
      let url;
      try { url = new URL(anchor.href); } catch { return false; }
      if (url.hostname !== expectedHost) return false;
      const segments = url.pathname.split('/').filter(Boolean);
      if (site === 'pexels') {
        return url.pathname.startsWith('/video/') && !url.pathname.startsWith('/download/');
      }
      if (site === 'pixabay') {
        return url.pathname.startsWith('/videos/') && segments[1] !== 'search' && segments.length >= 2;
      }
      if (site === 'mixkit') {
        if (!url.pathname.startsWith('/free-stock-video/')) return false;
        const last = segments.at(-1) || '';
        return /^.+-\\d+$/u.test(last);
      }
      if (site === 'coverr') return url.pathname.startsWith('/videos/');
      return /\\/image\\/[a-f0-9-]{36}\\/?$/u.test(url.pathname);
    });
    const seen = new Set();
    const items = [];
    let skippedPaid = 0;
    for (const anchor of candidates) {
      const url = new URL(anchor.href);
      url.search = ''; url.hash = '';
      if (seen.has(url.href)) continue;
      seen.add(url.href);
      let card = anchor.closest('article, figure, .item-grid__item, .item, [data-testid*="video-card"], [class*="videoCard"], [class*="video-card"], [class*="clip-card"], [class*="item--video"]');
      if (!card) {
        card = anchor.parentElement || anchor;
        for (let depth = 0; depth < 3 && card.parentElement && !card.querySelector('video,img,picture'); depth++) {
          const parent = card.parentElement;
          const siblingAssets = [...parent.querySelectorAll('a[href]')].filter(a => candidates.includes(a) && a.href !== anchor.href);
          if (siblingAssets.length) break;
          card = parent;
        }
      }
      const image = anchor.querySelector('img') || card.querySelector('img');
      const video = anchor.querySelector('video') || card.querySelector('video');
      const titleFromUrl = (url.pathname.split('/').filter(Boolean).at(-1) || '')
        .replace(/-\\d+$/u, '').replace(/-/gu, ' ');
      const label = clean(anchor.getAttribute('aria-label') || card.querySelector('h2,h3')?.textContent || image?.alt || anchor.innerText, 400);
      const title = clean(!label || label.length > 220 || /https?:|buy me a coffee|donat/iu.test(label) ? titleFromUrl : label, 240).replace(/^Image:\\s*/iu, '');
      const cardText = (card.innerText || '').trim().replace(/\\s+/gu, ' ').slice(0, 360);
      const thumbnail = safeUrl(image?.currentSrc || image?.src || video?.poster || video?.getAttribute('data-poster'));
      const signals = [url.href, title, thumbnail || '', card.className || '', cardText].join(' ');
      const premium = site === 'coverr' && /coverr-premium|coverr\\+|coverr plus|premium/i.test(signals);
      const aiGenerated = /user-ai-generation|ai.generated|generated.with.ai|généré.par.ia|ai-generated/i.test(signals);
      if (freeOnly && (premium || sponsoredPattern.test(signals))) { skippedPaid++; continue; }
      const download = site === 'pexels'
        ? anchor.closest('article')?.querySelector('a[href*="/download/video/"]')?.href || null
        : null;
      items.push({
        title,
        url: url.href,
        thumbnail,
        preview: safeUrl(video?.currentSrc || video?.src || video?.getAttribute('data-src') || video?.querySelector('source')?.src),
        preview_poster: safeUrl(video?.poster),
        visible_details: cardText || null,
        download_url: safeUrl(download),
        sponsored: sponsoredPattern.test(signals),
        premium,
        ai_generated: aiGenerated,
        in_viewport: !!anchor.getClientRects().length && anchor.getBoundingClientRect().bottom > 0 && anchor.getBoundingClientRect().top < innerHeight,
        kind: site === 'openverse' ? 'image' : 'video',
        media_id: site === 'openverse' ? url.pathname.split('/').filter(Boolean).at(-1) : url.pathname.match(/-(\\d+)\\/?$/u)?.[1] || null,
      });
      if (items.length >= limit) break;
    }
    const sponsored = anchors.filter((anchor) => sponsoredPattern.test(
      [anchor.href, anchor.innerText, anchor.getAttribute('aria-label')].join(' ')
    )).length;
    return {
      ...context,
      visible_items: items.length,
      loaded_items: items.length,
      items,
      sponsored_links_detected: sponsored,
      paid_items_skipped: skippedPaid,
      next_page: [...document.querySelectorAll('a[rel="next"],a[aria-label*="Next"],a[aria-label*="Suivant"]')].filter(visible).map(a=>safeUrl(a.href)).find(Boolean) || null,
      more_controls: context.controls.filter(c=>/load more|show more|charger|afficher plus|next|suivant/iu.test(c.name||'')),
    };
  })()`;
}
