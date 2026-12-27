import type { ResolvedTimelinePalette } from './timelineCanvasTheme';
import { usToX } from './timelineHitTest';

/** Bande réservée au-dessus des pistes : elles descendent d’autant et restent entières. */
export const RETENTION_RIBBON_HEIGHT_PX = 52;

const PLOT_TOP_PX = 14;
const PLOT_BOTTOM_PX = 46;
const LABEL_BASELINE_PX = 10;
const LABEL_FONT = '600 10px system-ui, -apple-system, sans-serif';
const WARNING_TEXT = 'Durée publiée différente du montage';

export interface RetentionOverlayData {
  platform: 'youtube' | 'tiktok';
  title: string;
  views: number | null;
  publishedDurationUs: number;
  durationDriftWarning: boolean;
  hookSec: number;
  hookHoldPct: number | null;
  points: Array<{ ratio: number; watchPct: number }>;
  /** Chutes retenues par le calcul Rust : l’interface les dessine sans les redéfinir. */
  drops: Array<{ startRatio: number; endRatio: number; dropPts: number }>;
}

/** Part regardée à un instant donné, entre deux points mesurés. */
function watchPctAt(points: RetentionOverlayData['points'], ratio: number): number {
  const next = points.findIndex((point) => point.ratio >= ratio);
  if (next === -1) return points[points.length - 1].watchPct;
  if (next === 0) return points[0].watchPct;
  const before = points[next - 1];
  const after = points[next];
  const span = after.ratio - before.ratio;
  return span > 0
    ? before.watchPct + ((ratio - before.ratio) / span) * (after.watchPct - before.watchPct)
    : after.watchPct;
}

/** Dessine la courbe de la vidéo publiée, fixe en haut du canvas pendant le défilement vertical. */
export function drawRetentionRibbon(
  ctx: CanvasRenderingContext2D,
  widthPx: number,
  scrollLeftPx: number,
  pixelsPerSecond: number,
  palette: ResolvedTimelinePalette,
  data: RetentionOverlayData,
): void {
  const { points, publishedDurationUs } = data;
  // Une vidéo revue en boucle dépasse 100 % : l’échelle suit pour ne pas écraser ses chutes.
  const ceiling = Math.max(100, ...points.map((point) => point.watchPct));
  const xAt = (ratio: number) => usToX(ratio * publishedDurationUs, pixelsPerSecond) - scrollLeftPx;
  const yAt = (watchPct: number) =>
    PLOT_BOTTOM_PX - (Math.max(0, watchPct) / ceiling) * (PLOT_BOTTOM_PX - PLOT_TOP_PX);

  ctx.save();
  ctx.font = LABEL_FONT;
  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = palette.bgPanel;
  ctx.fillRect(0, 0, widthPx, RETENTION_RIBBON_HEIGHT_PX);
  ctx.fillStyle = palette.separator;
  ctx.fillRect(0, RETENTION_RIBBON_HEIGHT_PX - 1, widthPx, 1);

  ctx.strokeStyle = palette.separator;
  ctx.lineWidth = 1;
  ctx.setLineDash([3, 3]);
  ctx.beginPath();
  ctx.moveTo(0, yAt(50));
  ctx.lineTo(widthPx, yAt(50));
  ctx.stroke();
  ctx.setLineDash([]);

  if (points.length > 1) {
    const trace = (from: number, to: number) => {
      ctx.moveTo(xAt(from), yAt(watchPctAt(points, from)));
      for (const point of points) {
        if (point.ratio > from && point.ratio < to) ctx.lineTo(xAt(point.ratio), yAt(point.watchPct));
      }
      ctx.lineTo(xAt(to), yAt(watchPctAt(points, to)));
    };
    const first = points[0].ratio;
    const last = points[points.length - 1].ratio;

    ctx.beginPath();
    trace(first, last);
    ctx.lineTo(xAt(last), PLOT_BOTTOM_PX);
    ctx.lineTo(xAt(first), PLOT_BOTTOM_PX);
    ctx.closePath();
    ctx.fillStyle = palette.accent;
    ctx.globalAlpha = 0.16;
    ctx.fill();
    ctx.globalAlpha = 1;

    ctx.lineWidth = 2;
    ctx.lineJoin = 'round';
    ctx.strokeStyle = palette.accent;
    ctx.beginPath();
    trace(first, last);
    ctx.stroke();

    for (const drop of data.drops) {
      const left = xAt(drop.startRatio);
      const right = xAt(drop.endRatio);
      if (right < 0 || left > widthPx) continue;
      ctx.fillStyle = palette.error;
      ctx.globalAlpha = 0.16;
      ctx.fillRect(left, PLOT_TOP_PX, right - left, PLOT_BOTTOM_PX - PLOT_TOP_PX);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = palette.error;
      ctx.beginPath();
      trace(drop.startRatio, drop.endRatio);
      ctx.stroke();

      // La perte s’écrit : la couleur seule ne suffit pas. Le texte évite la courbe et le bord.
      const text = `−${Math.round(drop.dropPts)} pts`;
      const textWidth = ctx.measureText(text).width;
      const curveY = yAt(watchPctAt(points, drop.endRatio));
      const textX = right + 5 + textWidth <= widthPx ? right + 5 : left - 5 - textWidth;
      ctx.fillText(text, textX, curveY < (PLOT_TOP_PX + PLOT_BOTTOM_PX) / 2 ? curveY + 13 : curveY - 6);
    }
  }

  const hookUs = data.hookSec * 1_000_000;
  if (hookUs <= publishedDurationUs) {
    ctx.fillStyle = palette.warning;
    ctx.fillRect(Math.round(xAt(hookUs / publishedDurationUs)), PLOT_TOP_PX, 1, PLOT_BOTTOM_PX - PLOT_TOP_PX);
  }

  const platform = data.platform === 'tiktok' ? 'TikTok' : 'YouTube';
  const heading =
    data.hookHoldPct === null ? platform : `${platform} · Hook ${data.hookSec} s : ${Math.round(data.hookHoldPct)} %`;
  const warningWidth = data.durationDriftWarning ? ctx.measureText(WARNING_TEXT).width : 0;
  if (warningWidth > 0) {
    ctx.fillStyle = palette.warning;
    ctx.fillText(WARNING_TEXT, Math.max(8, widthPx - warningWidth - 8), LABEL_BASELINE_PX);
  }
  // Sur une timeline étroite, l’avertissement passe avant le résumé, déjà lisible dans l’infobulle.
  if (8 + ctx.measureText(heading).width + 16 + warningWidth <= widthPx) {
    ctx.fillStyle = palette.textSecondary;
    ctx.fillText(heading, 8, LABEL_BASELINE_PX);
  }
  ctx.restore();
}
