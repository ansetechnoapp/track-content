import { resolveTokenColor, type ResolvedTimelinePalette } from './timelineCanvasTheme';
import { usToX } from './timelineHitTest';
import { truncateCanvasText } from './timelineTextLayout';
import {
  RETENTION_RIBBON_HEIGHT_PX,
  drawRetentionRibbon,
  type RetentionOverlayData,
} from './timelineRetentionOverlay';
import type {
  CanvasSelectionRect,
  CanvasTimelineClip,
  CanvasTimelineTrack,
} from './timelineCanvasTypes';

export interface TimelineRenderOptions {
  ctx: CanvasRenderingContext2D;
  widthPx: number;
  heightPx: number;
  dpr: number;
  scrollLeftPx: number;
  scrollTopPx: number;
  pixelsPerSecond: number;
  tracks: CanvasTimelineTrack[];
  palette: ResolvedTimelinePalette;
  selectionRect?: CanvasSelectionRect | null;
  gridStepSeconds?: number;
  hoveredClipId?: string | null;
  revealHalo?: { clipId: string; startedAtMs: number; untilMs: number } | null;
  nowMs?: number;
  retentionOverlay?: RetentionOverlayData | null;
  onImageReady?: () => void;
}

const MAX_THUMB_CACHE = 128;
const thumbCache = new Map<string, HTMLImageElement>();

function getCachedThumb(url: string, onReady?: () => void): HTMLImageElement | null {
  const existing = thumbCache.get(url);
  if (existing) {
    thumbCache.delete(url);
    thumbCache.set(url, existing);
    return existing.complete && existing.naturalWidth > 0 ? existing : null;
  }

  if (thumbCache.size >= MAX_THUMB_CACHE) {
    const oldestKey = thumbCache.keys().next().value;
    if (oldestKey) thumbCache.delete(oldestKey);
  }

  const img = new Image();
  img.decoding = 'async';
  img.onload = () => onReady?.();
  img.src = url;
  thumbCache.set(url, img);
  return null;
}

function drawRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  const radius = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + radius, y);
  ctx.lineTo(x + w - radius, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + radius);
  ctx.lineTo(x + w, y + h - radius);
  ctx.quadraticCurveTo(x + w, y + h, x + w - radius, y + h);
  ctx.lineTo(x + radius, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - radius);
  ctx.lineTo(x, y + radius);
  ctx.quadraticCurveTo(x, y, x + radius, y);
  ctx.closePath();
}

function drawWaveform(
  ctx: CanvasRenderingContext2D,
  peaks: number[],
  x: number,
  y: number,
  w: number,
  h: number,
  color: string,
  widthPx: number,
  sourceInUs = 0,
  clipDurationUs = 0,
  assetDurationUs = 0,
  waveformGain = 1,
  hasHeaderLabel = false,
): void {
  if (peaks.length === 0 || w < 2) return;
  const pxStart = Math.max(0, Math.floor(x));
  const pxEnd = Math.min(widthPx, Math.ceil(x + w));
  if (pxEnd <= pxStart) return;

  const totalLen = peaks.length;
  let normStart = 0;
  let normSpan = 1;
  if (assetDurationUs > 0 && clipDurationUs > 0) {
    normStart = Math.max(0, Math.min(1, sourceInUs / assetDurationUs));
    normSpan = Math.max(0.0001, Math.min(1 - normStart, clipDurationUs / assetDurationUs));
  }
  const gainScale = Math.max(0.15, Math.min(1.6, Number.isFinite(waveformGain) ? waveformGain : 1));

  const topPad = hasHeaderLabel && h >= 34 ? 14 : 3;
  const availH = Math.max(6, h - topPad - 3);
  const midY = y + topPad + availH / 2;
  const maxAmp = availH / 2;
  const barStep = 2;

  ctx.save();
  ctx.fillStyle = color;
  ctx.globalAlpha = 0.72;
  for (let px = pxStart; px < pxEnd; px += barStep) {
    const t0 = Math.max(0, Math.min(1, (px - x) / w));
    const t1 = Math.max(t0, Math.min(1, (px + barStep - x) / w));
    const i0 = Math.max(0, Math.min(totalLen - 1, Math.floor((normStart + t0 * normSpan) * totalLen)));
    const i1 = Math.max(i0 + 1, Math.min(totalLen, Math.ceil((normStart + t1 * normSpan) * totalLen)));
    let peak = 0;
    for (let i = i0; i < i1; i += 1) {
      const v = peaks[i];
      if (v > peak) peak = v;
    }
    const amp = Math.max(1, Math.min(1, peak * gainScale) * maxAmp);
    ctx.fillRect(px, midY - amp, 1.35, amp * 2);
  }
  ctx.restore();
}

function drawClip(
  ctx: CanvasRenderingContext2D,
  clip: CanvasTimelineClip,
  track: CanvasTimelineTrack,
  x: number,
  y: number,
  w: number,
  h: number,
  widthPx: number,
  palette: ResolvedTimelinePalette,
  pixelsPerSecond: number,
  scrollLeftPx: number,
  hovered: boolean,
  onImageReady?: () => void,
): void {
  const baseColor = resolveTokenColor(palette, clip.colorToken ?? track.colorToken, track.kind);

  ctx.save();
  if (clip.ghost) {
    drawRoundedRect(ctx, x, y, w, h, 4);
    ctx.fillStyle = palette.accent;
    ctx.globalAlpha = 0.18;
    ctx.fill();
    ctx.globalAlpha = 0.92;
    ctx.setLineDash([5, 4]);
    ctx.strokeStyle = palette.accent;
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.setLineDash([]);
    if (w >= 30 && clip.label) {
      ctx.font = '600 11px system-ui, -apple-system, sans-serif';
      ctx.fillStyle = palette.textPrimary;
      ctx.textBaseline = 'middle';
      const label = truncateCanvasText(ctx, clip.label, w - 14);
      if (label) ctx.fillText(label, x + 7, y + h / 2);
    }
    ctx.restore();
    return;
  }

  if (clip.disabled || track.hidden) {
    ctx.globalAlpha = 0.36;
  } else if (clip.muted || track.muted) {
    ctx.globalAlpha = 0.45;
  } else if (clip.candidate) {
    ctx.globalAlpha = 0.8;
  }

  drawRoundedRect(ctx, x, y, w, h, 4);
  ctx.fillStyle = palette.bgSurface;
  ctx.fill();

  ctx.save();
  ctx.clip();
  ctx.fillStyle = baseColor;
  ctx.globalAlpha = clip.selected ? 0.32 : 0.18;
  ctx.fillRect(x, y, w, h);

  let drewThumb = false;
  if (clip.thumbUrl && w >= 20) {
    const img = getCachedThumb(clip.thumbUrl, onImageReady);
    if (img && img.naturalHeight > 0) {
      drewThumb = true;
      const tileW = Math.max(24, Math.round((h * img.naturalWidth) / img.naturalHeight));
      const visStart = Math.max(x, 0);
      const visEnd = Math.min(x + w, widthPx);
      const firstTile = x + Math.floor((visStart - x) / tileW) * tileW;
      ctx.globalAlpha = 0.62;
      for (let tx = firstTile; tx < visEnd; tx += tileW) {
        ctx.drawImage(img, tx, y, tileW, h);
        if (tx > x) {
          ctx.fillStyle = 'rgba(0, 0, 0, 0.24)';
          ctx.fillRect(tx, y, 1, h);
        }
      }
    }
  }

  if (clip.waveformPeaks && clip.waveformPeaks.length > 0) {
    drawWaveform(
      ctx,
      clip.waveformPeaks,
      x + 2,
      y,
      Math.max(0, w - 4),
      h,
      baseColor,
      widthPx,
      clip.sourceInUs ?? 0,
      clip.durationUs,
      clip.assetDurationUs ?? 0,
      clip.waveformGain ?? 1,
      w >= 28 && Boolean(clip.label),
    );
  }

  if (clip.fades) {
    ctx.globalAlpha = 0.36;
    ctx.fillStyle = palette.bgCanvas;
    if (clip.fades.inUs > 0) {
      const fw = Math.min(w, usToX(clip.fades.inUs, pixelsPerSecond));
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + fw, y);
      ctx.lineTo(x, y + h);
      ctx.closePath();
      ctx.fill();
      ctx.globalAlpha = 0.85;
      ctx.strokeStyle = palette.textPrimary;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x, y + h);
      ctx.lineTo(x + fw, y);
      ctx.stroke();
    }
    if (clip.fades.outUs > 0) {
      const fw = Math.min(w, usToX(clip.fades.outUs, pixelsPerSecond));
      ctx.globalAlpha = 0.36;
      ctx.fillStyle = palette.bgCanvas;
      ctx.beginPath();
      ctx.moveTo(x + w, y);
      ctx.lineTo(x + w - fw, y);
      ctx.lineTo(x + w, y + h);
      ctx.closePath();
      ctx.fill();
      ctx.globalAlpha = 0.85;
      ctx.strokeStyle = palette.textPrimary;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x + w - fw, y);
      ctx.lineTo(x + w, y + h);
      ctx.stroke();
    }
  }

  if (clip.envelopePoints && clip.envelopePoints.length > 0) {
    ctx.globalAlpha = 0.92;
    ctx.strokeStyle = palette.accent;
    ctx.fillStyle = palette.accent;
    ctx.lineWidth = 1.5;
    if (clip.envelopePoints.length > 1) {
      ctx.beginPath();
      clip.envelopePoints.forEach((pt, idx) => {
        const px = usToX(pt.timeUs, pixelsPerSecond) - scrollLeftPx;
        const py = y + h - Math.max(0, Math.min(1, pt.value)) * h;
        if (idx === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      });
      ctx.stroke();
    }
    for (const pt of clip.envelopePoints) {
      const px = usToX(pt.timeUs, pixelsPerSecond) - scrollLeftPx;
      const py = y + h - Math.max(0, Math.min(1, pt.value)) * h;
      ctx.beginPath();
      ctx.arc(px, py, 3.2, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  if (w >= 26) {
    if (drewThumb) {
      const scrimH = Math.min(h, 19);
      const grad = ctx.createLinearGradient(0, y, 0, y + scrimH);
      grad.addColorStop(0, 'rgba(9, 13, 22, 0.78)');
      grad.addColorStop(1, 'rgba(9, 13, 22, 0.12)');
      ctx.globalAlpha = 1;
      ctx.fillStyle = grad;
      ctx.fillRect(x, y, w, scrimH);
    }

    const leftPad = clip.transitionInLabel ? 12 : 6;
    const rightPad = clip.transitionOutLabel ? 12 : 6;
    const labelBudget = Math.max(0, w - leftPad - rightPad);

    ctx.globalAlpha = 1;
    ctx.font = clip.selected
      ? '700 11px system-ui, -apple-system, sans-serif'
      : '600 11px system-ui, -apple-system, sans-serif';
    ctx.fillStyle = drewThumb ? '#f8fafc' : palette.textPrimary;
    ctx.textBaseline = 'middle';
    const rawLabel = clip.badge ? `${clip.label} [${clip.badge}]` : clip.label;
    const labelText = truncateCanvasText(ctx, rawLabel, labelBudget);
    if (labelText) {
      ctx.fillText(labelText, x + leftPad, y + Math.min(h / 2, drewThumb ? 10 : 12));
    }
    if (clip.sublabel && h >= 36 && !drewThumb && !(clip.waveformPeaks && clip.waveformPeaks.length > 0)) {
      ctx.font = '400 10px system-ui, -apple-system, sans-serif';
      ctx.fillStyle = palette.textMuted;
      const subText = truncateCanvasText(ctx, clip.sublabel, labelBudget);
      if (subText) ctx.fillText(subText, x + leftPad, y + 25);
    }
  }

  if (clip.transitionInLabel && w >= 16) {
    ctx.globalAlpha = 0.92;
    ctx.fillStyle = palette.warning;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + 9, y);
    ctx.lineTo(x, y + h);
    ctx.closePath();
    ctx.fill();
  }
  if (clip.transitionOutLabel && w >= 16) {
    ctx.globalAlpha = 0.92;
    ctx.fillStyle = palette.warning;
    ctx.beginPath();
    ctx.moveTo(x + w, y);
    ctx.lineTo(x + w - 9, y);
    ctx.lineTo(x + w, y + h);
    ctx.closePath();
    ctx.fill();
  }

  if (clip.keyframes) {
    ctx.globalAlpha = 1;
    ctx.fillStyle = palette.warning;
    const ky = y + h - 7;
    for (const kf of clip.keyframes) {
      const kx = usToX(kf.timeUs, pixelsPerSecond) - scrollLeftPx;
      if (kx < -6 || kx > widthPx + 6) continue;
      ctx.beginPath();
      ctx.moveTo(kx, ky - 4);
      ctx.lineTo(kx + 4, ky);
      ctx.lineTo(kx, ky + 4);
      ctx.lineTo(kx - 4, ky);
      ctx.closePath();
      ctx.fill();
    }
  }

  if ((clip.selected || hovered) && !clip.locked && w >= 28) {
    ctx.globalAlpha = 0.9;
    ctx.fillStyle = clip.selected ? palette.accent : palette.textPrimary;
    const gripH = Math.min(14, Math.max(6, h - 10));
    const gripY = y + (h - gripH) / 2;
    ctx.fillRect(x + 2, gripY, 2, gripH);
    ctx.fillRect(x + w - 4, gripY, 2, gripH);
  }

  if (clip.fades && (clip.selected || hovered || clip.fades.inUs > 0 || clip.fades.outUs > 0) && w >= 36) {
    const inW = Math.min(w - 6, Math.max(0, usToX(clip.fades.inUs, pixelsPerSecond)));
    const outW = Math.min(w - 6, Math.max(0, usToX(clip.fades.outUs, pixelsPerSecond)));
    ctx.globalAlpha = 0.95;
    ctx.fillStyle = palette.textPrimary;
    ctx.beginPath();
    ctx.arc(x + Math.max(4, inW), y + 4, 2.8, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.arc(x + w - Math.max(4, outW), y + 4, 2.8, 0, Math.PI * 2);
    ctx.fill();
  }

  ctx.restore();

  drawRoundedRect(ctx, x, y, w, h, 4);
  if (clip.dashed || clip.candidate) {
    ctx.setLineDash([4, 3]);
  }
  ctx.strokeStyle = clip.selected ? palette.accent : clip.locked ? palette.warning : baseColor;
  ctx.lineWidth = clip.selected ? 2 : 1;
  ctx.stroke();

  ctx.restore();
}

/** Contour net du clip survolé, puis lueur amortie du clip qu'on vient de montrer. */
function drawClipEmphasis(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  palette: ResolvedTimelinePalette,
  hovered: boolean,
  haloStrength: number,
): void {
  if (!hovered && haloStrength <= 0) return;
  ctx.save();
  ctx.strokeStyle = palette.accent;
  if (haloStrength > 0) {
    ctx.shadowColor = palette.accent;
    ctx.shadowBlur = 14 * haloStrength;
    ctx.globalAlpha = 0.35 + 0.65 * haloStrength;
    ctx.lineWidth = 1.5 + 2 * haloStrength;
    drawRoundedRect(ctx, x, y, w, h, 4);
    ctx.stroke();
    ctx.shadowBlur = 0;
    ctx.globalAlpha = 1;
  }
  if (hovered) {
    ctx.lineWidth = 1.5;
    drawRoundedRect(ctx, x, y, w, h, 4);
    ctx.stroke();
  }
  ctx.restore();
}

export function renderTimelineCanvas(options: TimelineRenderOptions): void {
  const {
    ctx,
    widthPx,
    heightPx,
    dpr,
    scrollLeftPx,
    scrollTopPx,
    pixelsPerSecond,
    tracks,
    palette,
    selectionRect,
    gridStepSeconds = 1,
    hoveredClipId = null,
    revealHalo = null,
    nowMs = 0,
    retentionOverlay = null,
    onImageReady,
  } = options;
  const haloStrength =
    revealHalo && nowMs < revealHalo.untilMs
      ? Math.min(1, (revealHalo.untilMs - nowMs) / Math.max(1, revealHalo.untilMs - revealHalo.startedAtMs))
      : 0;

  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, widthPx, heightPx);

  ctx.fillStyle = palette.bgCanvas;
  ctx.fillRect(0, 0, widthPx, heightPx);

  const firstTrackY = (retentionOverlay ? RETENTION_RIBBON_HEIGHT_PX : 0) - scrollTopPx;
  let trackY = firstTrackY;
  for (let i = 0; i < tracks.length; i += 1) {
    const track = tracks[i];
    const h = track.heightPx;
    if (trackY + h >= 0 && trackY <= heightPx) {
      ctx.fillStyle = i % 2 === 0 ? palette.bgPanel : palette.bgCanvas;
      ctx.fillRect(0, trackY, widthPx, h);

      ctx.fillStyle = palette.separator;
      ctx.fillRect(0, trackY + h - 1, widthPx, 1);
    }
    trackY += h;
  }

  if (pixelsPerSecond > 0 && gridStepSeconds > 0) {
    const stepPx = gridStepSeconds * pixelsPerSecond;
    if (stepPx >= 12) {
      const startSec = Math.floor(scrollLeftPx / stepPx) * gridStepSeconds;
      const endSec = Math.ceil((scrollLeftPx + widthPx) / stepPx) * gridStepSeconds;
      ctx.strokeStyle = palette.separator;
      ctx.globalAlpha = 0.45;
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (let s = startSec; s <= endSec; s += gridStepSeconds) {
        const gx = Math.round(s * pixelsPerSecond - scrollLeftPx) + 0.5;
        ctx.moveTo(gx, 0);
        ctx.lineTo(gx, heightPx);
      }
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
  }

  trackY = firstTrackY;
  const visibleLeftUs = Math.max(0, Math.floor((scrollLeftPx / Math.max(1, pixelsPerSecond)) * 1_000_000));
  const visibleRightUs = Math.ceil(((scrollLeftPx + widthPx) / Math.max(1, pixelsPerSecond)) * 1_000_000);

  for (const track of tracks) {
    const h = track.heightPx;
    if (trackY + h >= 0 && trackY <= heightPx) {
      if (track.markers) {
        for (const marker of track.markers) {
          const mx = usToX(marker.startUs, pixelsPerSecond) - scrollLeftPx;
          const mw = marker.endUs
            ? Math.max(2, usToX(marker.endUs - marker.startUs, pixelsPerSecond))
            : 2;
          if (mx + mw < 0 || mx > widthPx) continue;
          ctx.save();
          ctx.fillStyle = resolveTokenColor(palette, marker.colorToken, 'markers');
          ctx.globalAlpha =
            marker.kind === 'work_area'
              ? 0.14
              : marker.kind === 'share_range' || marker.kind === 'silence'
                ? 0.2
                : 0.65;
          ctx.fillRect(mx, trackY, mw, h);
          if (marker.label && mw >= 18) {
            ctx.globalAlpha = 0.9;
            ctx.font = '700 10px system-ui, -apple-system, sans-serif';
            const mkLabel = truncateCanvasText(ctx, marker.label, mw - 8);
            if (mkLabel) ctx.fillText(mkLabel, mx + 4, trackY + 12);
          }
          ctx.restore();
        }
      }

      for (const clip of track.clips) {
        const clipEndUs = clip.startUs + clip.durationUs;
        if (clipEndUs < visibleLeftUs || clip.startUs > visibleRightUs) continue;
        const cx = usToX(clip.startUs, pixelsPerSecond) - scrollLeftPx;
        const cw = Math.max(4, usToX(clip.durationUs, pixelsPerSecond));
        drawClip(
          ctx,
          clip,
          track,
          cx,
          trackY + 3,
          cw,
          Math.max(8, h - 6),
          widthPx,
          palette,
          pixelsPerSecond,
          scrollLeftPx,
          clip.id === hoveredClipId,
          onImageReady,
        );
        if (!clip.ghost) {
          drawClipEmphasis(
            ctx,
            cx,
            trackY + 3,
            cw,
            Math.max(8, h - 6),
            palette,
            clip.id === hoveredClipId,
            clip.id === revealHalo?.clipId ? haloStrength : 0,
          );
        }
      }
    }
    trackY += h;
  }

  if (selectionRect) {
    const x = Math.min(selectionRect.x0, selectionRect.x1);
    const y = Math.min(selectionRect.y0, selectionRect.y1);
    const w = Math.abs(selectionRect.x1 - selectionRect.x0);
    const h = Math.abs(selectionRect.y1 - selectionRect.y0);
    ctx.save();
    ctx.fillStyle = palette.accent;
    ctx.globalAlpha = 0.16;
    ctx.fillRect(x, y, w, h);
    ctx.globalAlpha = 0.9;
    ctx.strokeStyle = palette.accent;
    ctx.lineWidth = 1;
    ctx.strokeRect(x, y, w, h);
    ctx.restore();
  }

  if (retentionOverlay) {
    drawRetentionRibbon(ctx, widthPx, scrollLeftPx, pixelsPerSecond, palette, retentionOverlay);
  }
}
