const MAX_FONT_CACHE = 8;
const MAX_WIDTH_ENTRIES_PER_FONT = 2_000;
const MAX_RAW_CHARS = 240;

const widthCacheByFont = new Map<string, Map<string, number>>();

function getFontCache(font: string): Map<string, number> {
  let cache = widthCacheByFont.get(font);
  if (cache) return cache;
  if (widthCacheByFont.size >= MAX_FONT_CACHE) {
    const oldest = widthCacheByFont.keys().next().value;
    if (oldest) widthCacheByFont.delete(oldest);
  }
  cache = new Map<string, number>();
  widthCacheByFont.set(font, cache);
  return cache;
}

function measureCached(ctx: CanvasRenderingContext2D, text: string): number {
  const cache = getFontCache(ctx.font);
  const hit = cache.get(text);
  if (hit !== undefined) return hit;
  const width = ctx.measureText(text).width;
  if (cache.size >= MAX_WIDTH_ENTRIES_PER_FONT) {
    const oldest = cache.keys().next().value;
    if (oldest) cache.delete(oldest);
  }
  cache.set(text, width);
  return width;
}

/**
 * Normalise et tronque une chaîne avec « … » pour tenir strictement dans `maxWidthPx`
 * sans jamais passer le 4e argument `maxWidth` de `fillText` (qui écrase horizontalement les glyphes).
 */
export function truncateCanvasText(
  ctx: CanvasRenderingContext2D,
  rawText: string,
  maxWidthPx: number,
): string {
  if (!rawText || maxWidthPx < 14) return '';
  const trimmed =
    rawText.length > MAX_RAW_CHARS
      ? rawText.slice(0, MAX_RAW_CHARS)
      : rawText;
  const normalized = trimmed.replace(/\s+/g, ' ').trim();
  if (!normalized) return '';
  if (measureCached(ctx, normalized) <= maxWidthPx) {
    return normalized;
  }

  const ellipsis = '…';
  const ellipsisW = measureCached(ctx, ellipsis);
  if (ellipsisW >= maxWidthPx) return '';
  const budget = maxWidthPx - ellipsisW;

  let lo = 1;
  let hi = normalized.length - 1;
  let best = '';
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const candidate = normalized.slice(0, mid).trimEnd();
    if (measureCached(ctx, candidate) <= budget) {
      best = candidate;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return best ? `${best}${ellipsis}` : '';
}
