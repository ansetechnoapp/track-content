import type { BrowserViewportRect } from './types';

/**
 * Surfaces flottantes posées au-dessus de la page Chromium. L’hôte natif les
 * découpe dans la page; toute nouvelle surface flottante doit figurer ici,
 * sinon elle resterait cachée derrière le navigateur.
 */
const FLOATING_SURFACES = [
  '.popover',
  '.app-ctx-menu',
  '.toast',
  '.context-auto-toast',
  '.jobs-tray',
  '.sidebar.hover-overlay',
  '.tc-tooltip.is-visible',
].join(',');

/** Durée des animations d’ouverture pendant lesquelles un rectangle peut bouger. */
const SETTLE_MS = 320;

export function floatingRectsOver(slot: BrowserViewportRect): BrowserViewportRect[] {
  const rects: BrowserViewportRect[] = [];
  for (const element of document.querySelectorAll(FLOATING_SURFACES)) {
    const box = element.getBoundingClientRect();
    const x = Math.max(slot.x, box.left);
    const y = Math.max(slot.y, box.top);
    const width = Math.min(slot.x + slot.width, box.right) - x;
    const height = Math.min(slot.y + slot.height, box.bottom) - y;
    if (width > 0 && height > 0) rects.push({ x, y, width, height });
  }
  return rects;
}

/**
 * Appelle `sync` après chaque changement du DOM, puis à chaque image tant qu’une
 * animation peut déplacer une surface. Aucun travail quand l’interface est immobile.
 */
export function watchFloatingSurfaces(sync: () => void): () => void {
  let frame: number | null = null;
  let settleUntil = 0;
  const tick = () => {
    frame = null;
    sync();
    if (performance.now() < settleUntil && document.querySelector(FLOATING_SURFACES)) {
      frame = window.requestAnimationFrame(tick);
    }
  };
  const observer = new MutationObserver(() => {
    settleUntil = performance.now() + SETTLE_MS;
    if (frame === null) frame = window.requestAnimationFrame(tick);
  });
  observer.observe(document.body, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['class', 'style'],
  });
  return () => {
    observer.disconnect();
    if (frame !== null) window.cancelAnimationFrame(frame);
  };
}
