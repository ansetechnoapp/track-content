export interface StageRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

const EDGE = 10;

/** Au-dessus de la cible ; en dessous si la place manque ; jamais collé au bord de l'aperçu. */
export function placeContextBar(opts: {
  target: StageRect;
  stageW: number;
  stageH: number;
  barW: number;
  barH: number;
  /** Les poignées natives (rotation) occupent déjà l'espace juste au-dessus du cadre. */
  gapAbove: number;
}): { top: number; left: number } {
  const { target, stageW, stageH, barW, barH } = opts;
  const above = target.y - opts.gapAbove - barH;
  const below = target.y + target.h + 10;
  const fitsBelow = below + barH + EDGE <= stageH;
  const top = above >= EDGE ? above : fitsBelow ? below : Math.min(below, stageH - barH - EDGE);
  const half = barW / 2;
  const center = target.x + target.w / 2;
  return {
    top: Math.max(EDGE, Math.min(stageH - barH - EDGE, top)),
    left: stageW <= barW + EDGE * 2 ? stageW / 2 : Math.max(half + EDGE, Math.min(stageW - half - EDGE, center)),
  };
}

/** Couleurs hexadécimales déjà présentes dans la scène, sans doublon. */
export function sceneSwatches(source: unknown, max: number): string[] {
  const found = JSON.stringify(source).match(/#[0-9a-fA-F]{6}\b/g) ?? [];
  return [...new Set(found.map((c) => c.toUpperCase()))].slice(0, max);
}
