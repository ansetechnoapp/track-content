const SEARCH_ROUTES = Object.freeze({
  pexels: (query) => `https://www.pexels.com/search/videos/?q=${encodeURIComponent(query)}`,
  pixabay: (query) => `https://pixabay.com/videos/search/${encodeURIComponent(query)}/`,
  mixkit: (query) => `https://mixkit.co/free-stock-video/discover/${mixkitSlug(query)}/`,
  coverr: (query) => `https://coverr.co/s?q=${encodeURIComponent(query)}`,
  openverse: (query) => `https://openverse.org/search/image?q=${encodeURIComponent(query)}`,
});

function mixkitSlug(query) {
  return query
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, '-')
    .replace(/^-+|-+$/gu, '');
}

export const BROLL_SEARCH_SITES = Object.freeze(Object.keys(SEARCH_ROUTES));

export function buildBrollSearchUrl(site, rawQuery, filters = {}) {
  const provider = String(site || '').trim().toLowerCase();
  const query = String(rawQuery || '').normalize('NFKC').trim().replace(/\s+/gu, ' ');
  if (!query) throw new Error('Indiquer les mots-clés de la recherche B-roll.');

  const route = SEARCH_ROUTES[provider];
  if (!route) throw new Error(`Source B-roll inconnue : ${provider || '(vide)'}. Sources : ${BROLL_SEARCH_SITES.join(', ')}.`);

  if (!filters || typeof filters !== 'object' || Array.isArray(filters)) throw new Error('Filtres B-roll invalides.');

  if (provider === 'mixkit' && !mixkitSlug(query)) throw new Error('Mixkit requiert une recherche textuelle pour construire sa route discover.');

  const url = new URL(route(query));
  const orientation = String(filters.orientation || '').trim().toLowerCase();
  const resolution = String(filters.resolution || '').trim().toLowerCase();
  const applied = {};

  if (orientation) {
    if (provider !== 'pexels') throw new Error(`Le filtre d’orientation automatisé n’est validé que pour Pexels; applique-le dans l’interface ${provider}.`);
    const value = ({ landscape: 'landscape', horizontal: 'landscape', portrait: 'portrait', vertical: 'portrait', square: 'square' })[orientation];
    if (!value) throw new Error('Orientation Pexels : horizontal/landscape, vertical/portrait ou square.');
    url.searchParams.set('orientation', value);
    applied.orientation = value;
  }

  if (resolution) {
    if (resolution !== '4k' || !['pexels', 'pixabay'].includes(provider)) {
      throw new Error('Le filtre automatisé --resolution 4k est validé sur Pexels et Pixabay; règle les autres résolutions dans le site.');
    }
    if (provider === 'pixabay') url.searchParams.set('resolution_4k', '1');
    else url.searchParams.set('resolution_name', '4K');
    applied.resolution = '4k';
  }

  return { url: url.href, filters: applied };
}
