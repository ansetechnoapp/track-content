import { resolveTokenColor, type ResolvedTimelinePalette } from './timelineCanvasTheme';
import { usToX } from './timelineHitTest';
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
): void {
  if (peaks.length === 0 || w < 2) return;
  const midY = y + h / 2;
  const maxAmp = (h - 6) / 2;
  const step = w / peaks.length;

  const path = new Path2D();
  for (let i = 0; i < peaks.length; i += 1) {
    const amp = Math.max(0.05, Math.min(1, peaks[i])) * maxAmp;
    const px = x + i * step;
    path.moveTo(px, midY - amp);
    path.lineTo(px, midY + amp);
  }
  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = Math.max(1, Math.min(2, step * 0.7));
  ctx.globalAlpha = 0.65;
  ctx.stroke(path);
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
  palette: ResolvedTimelinePalette,
  pixelsPerSecond: number,
  scrollLeftPx: number,
  onImageReady?: () => void,
): void {
  const baseColor = resolveTokenColor(palette, clip.colorToken ?? track.colorToken, track.kind);

  ctx.save();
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
  ctx.globalAlpha = clip.selected ? 0.34 : 0.2;
  ctx.fillRect(x, y, w, h);

  if (clip.thumbUrl && w >= 20) {
    const img = getCachedThumb(clip.thumbUrl, onImageReady);
    if (img) {
      const tileW = Math.min(w, Math.max(20, Math.round((h * img.naturalWidth) / img.naturalHeight)));
      ctx.globalAlpha = 0.55;
      ctx.drawImage(img, x, y, tileW, h);
    }
  }

  if (clip.waveformPeaks && clip.waveformPeaks.length > 0) {
    drawWaveform(ctx, clip.waveformPeaks, x + 2, y + 2, w - 4, h - 4, baseColor);
  }

  if (clip.fades) {
    ctx.globalAlpha = 0.35;
    ctx.fillStyle = palette.bgCanvas;
    if (clip.fades.inUs > 0) {
      const fw = Math.min(w, usToX(clip.fades.inUs, pixelsPerSecond));
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + fw, y);
      ctx.lineTo(x, y + h);
      ctx.closePath();
      ctx.fill();
    }
    if (clip.fades.outUs > 0) {
      const fw = Math.min(w, usToX(clip.fades.outUs, pixelsPerSecond));
      ctx.beginPath();
      ctx.moveTo(x + w, y);
      ctx.lineTo(x + w - fw, y);
      ctx.lineTo(x + w, y + h);
      ctx.closePath();
      ctx.fill();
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
    ctx.globalAlpha = 1;
    ctx.font = clip.selected
      ? '700 11px system-ui, -apple-system, sans-serif'
      : '600 11px system-ui, -apple-system, sans-serif';
    ctx.fillStyle = palette.textPrimary;
    ctx.textBaseline = 'middle';
    const labelText = clip.badge ? `${clip.label} [${clip.badge}]` : clip.label;
    ctx.fillText(labelText, x + 6, y + Math.min(h / 2, 13), w - 12);
    if (clip.sublabel && h >= 32) {
      ctx.font = '400 10px system-ui, -apple-system, sans-serif';
      ctx.fillStyle = palette.textMuted;
      ctx.fillText(clip.sublabel, x + 6, y + 25, w - 12);
    }
  }

  if (clip.keyframes) {
    ctx.globalAlpha = 1;
    ctx.fillStyle = palette.warning;
    const ky = y + 10;
    for (const kf of clip.keyframes) {
      const kx = usToX(kf.timeUs, pixelsPerSecond) - scrollLeftPx;
      ctx.beginPath();
      ctx.moveTo(kx, ky - 4);
      ctx.lineTo(kx + 4, ky);
      ctx.lineTo(kx, ky + 4);
      ctx.lineTo(kx - 4, ky);
      ctx.closePath();
      ctx.fill();
    }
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

  let trackY = -scrollTopPx;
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

  trackY = -scrollTopPx;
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
            ctx.fillText(marker.label, mx + 4, trackY + 12, mw - 8);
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
          palette,
          pixelsPerSecond,
          scrollLeftPx,
          onImageReady,
        );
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
}
