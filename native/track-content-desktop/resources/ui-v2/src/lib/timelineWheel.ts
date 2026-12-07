/**
 * Utilitaires partagés pour le zoom et le défilement à la molette dans les timelines UI v2.
 *
 * Aligne le comportement WebView2 sur `egui` :
 * - `Ctrl + molette`, `Cmd + molette`, `Maj + molette` et pinch-to-zoom (`ctrlKey`) déclenchent le zoom.
 * - Sous Windows/Chromium, `Maj + molette` convertit `deltaY` en `deltaX` (`deltaY === 0`),
 *   d’où l’utilisation de l’axe dominant après normalisation de `deltaMode`.
 */

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

/**
 * Normalise un `WheelEvent` en pixels sur l’axe dominant (`deltaY` prioritaire à magnitude égale).
 */
export function normalizeWheelDelta(event: WheelEvent): number {
  const scale =
    event.deltaMode === 1
      ? 32
      : event.deltaMode === 2
        ? 320
        : 1;
  const dx = Number.isFinite(event.deltaX) ? event.deltaX * scale : 0;
  const dy = Number.isFinite(event.deltaY) ? event.deltaY * scale : 0;
  return Math.abs(dy) >= Math.abs(dx) ? dy : dx;
}

/**
 * Indique si l’événement molette correspond à un geste de zoom timeline (`Ctrl`, `Cmd` ou `Maj`).
 */
export function isZoomWheelGesture(event: WheelEvent): boolean {
  return event.ctrlKey || event.metaKey || event.shiftKey;
}

/**
 * Calcule le facteur multiplicatif de zoom pour un cran/geste molette ou pincement (`1` si nul).
 *
 * Les pincements pavé tactile sous Windows/Chromium émettent `ctrlKey: true` avec de petits
 * deltas (souvent fractionnaires, `< 40` px/évènement) : une sensibilité de `0.01` aligne
 * la réactivité sur `egui`, tandis que les crans de molette discrets (`±100` px) utilisent `0.0018`.
 */
export function computeWheelZoomFactor(event: WheelEvent): number {
  const deltaPx = normalizeWheelDelta(event);
  if (!Number.isFinite(deltaPx) || deltaPx === 0) return 1;
  const isTrackpadPinch =
    event.ctrlKey && (!Number.isInteger(deltaPx) || Math.abs(deltaPx) < 40);
  const sensitivity = isTrackpadPinch ? 0.01 : 0.0018;
  return Math.exp(clamp(-deltaPx * sensitivity, -0.5, 0.5));
}

/**
 * Attache un écouteur `wheel` non passif afin de pouvoir appeler `preventDefault()` dans WebView2.
 */
export function attachNonPassiveWheel(
  element: HTMLElement | null,
  handler: (event: WheelEvent) => void,
): () => void {
  if (!element) return () => {};
  element.addEventListener('wheel', handler, { passive: false });
  return () => element.removeEventListener('wheel', handler);
}
