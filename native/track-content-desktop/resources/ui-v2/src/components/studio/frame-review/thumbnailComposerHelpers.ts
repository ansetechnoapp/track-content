import type { StageWorldConfig } from '../../../lib/types';

export type ThumbnailPresetId =
  | 'documentary_punch'
  | 'tech_neon'
  | 'editorial_clean'
  | 'custom';

export interface ThumbnailComposerState {
  preset: ThumbnailPresetId;
  worldId: string | null;
  backgroundBlurPx: number;
  contrast: number;
  saturation: number;
  vignette: number;
  lightColor: string;
  lightX: number;
  lightY: number;
  lightIntensity: number;
  lightRadius: number;
  headline: string;
  headlineSizePx: number;
  headlineYPercent: number;
  headlineTiltDeg: number;
  headlineColor: string;
  strokeColor: string;
  highlightBox: boolean;
  badge: string;
  accentColor: string;
  outputName: string;
  format: 'png' | 'jpg';
}

export interface ThumbnailPresetDef {
  id: Exclude<ThumbnailPresetId, 'custom'>;
  label: string;
  patch: Partial<ThumbnailComposerState>;
}

export const THUMBNAIL_PRESETS: ThumbnailPresetDef[] = [
  {
    id: 'documentary_punch',
    label: 'Documentaire Choc',
    patch: {
      preset: 'documentary_punch',
      worldId: 'doc_old_paper',
      backgroundBlurPx: 2.5,
      contrast: 1.18,
      saturation: 1.12,
      vignette: 0.55,
      headlineColor: '#facc15',
      strokeColor: '#09090b',
      accentColor: '#ef4444',
      headlineTiltDeg: -2.5,
      highlightBox: false,
      lightColor: '#ffcf87',
      lightIntensity: 0.45,
      lightX: 74,
      lightY: 22,
      lightRadius: 48,
    },
  },
  {
    id: 'tech_neon',
    label: 'Tech Néon',
    patch: {
      preset: 'tech_neon',
      worldId: 'tech_neon',
      backgroundBlurPx: 3.0,
      contrast: 1.24,
      saturation: 1.28,
      vignette: 0.48,
      headlineColor: '#f8fafc',
      strokeColor: '#020617',
      accentColor: '#38bdf8',
      headlineTiltDeg: 0,
      highlightBox: false,
      lightColor: '#38bdf8',
      lightIntensity: 0.62,
      lightX: 22,
      lightY: 26,
      lightRadius: 52,
    },
  },
  {
    id: 'editorial_clean',
    label: 'Éditorial Épuré',
    patch: {
      preset: 'editorial_clean',
      worldId: 'clean_studio',
      backgroundBlurPx: 1.5,
      contrast: 1.1,
      saturation: 1.05,
      vignette: 0.25,
      headlineColor: '#ffffff',
      strokeColor: '#111827',
      accentColor: '#f97316',
      headlineTiltDeg: 0,
      highlightBox: true,
      lightColor: '#fef3c7',
      lightIntensity: 0.3,
      lightX: 50,
      lightY: 28,
      lightRadius: 62,
    },
  },
];

export function createDefaultThumbnailState(): ThumbnailComposerState {
  const first = THUMBNAIL_PRESETS[0].patch;
  return {
    preset: 'documentary_punch',
    worldId: first.worldId ?? 'doc_old_paper',
    backgroundBlurPx: first.backgroundBlurPx ?? 2.5,
    contrast: first.contrast ?? 1.18,
    saturation: first.saturation ?? 1.12,
    vignette: first.vignette ?? 0.55,
    lightColor: first.lightColor ?? '#ffcf87',
    lightX: first.lightX ?? 74,
    lightY: first.lightY ?? 22,
    lightIntensity: first.lightIntensity ?? 0.45,
    lightRadius: first.lightRadius ?? 48,
    headline: 'TITRE CHOC',
    headlineSizePx: 96,
    headlineYPercent: 78,
    headlineTiltDeg: first.headlineTiltDeg ?? -2.5,
    headlineColor: first.headlineColor ?? '#facc15',
    strokeColor: first.strokeColor ?? '#09090b',
    highlightBox: first.highlightBox ?? false,
    badge: '',
    accentColor: first.accentColor ?? '#ef4444',
    outputName: 'thumbnail-youtube',
    format: 'png',
  };
}

export function applyThumbnailPreset(
  current: ThumbnailComposerState,
  presetId: Exclude<ThumbnailPresetId, 'custom'>,
): ThumbnailComposerState {
  const def = THUMBNAIL_PRESETS.find((p) => p.id === presetId);
  if (!def) return current;
  return { ...current, ...def.patch, preset: presetId };
}

function drawRoundedRectPath(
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

function wrapHeadlineLines(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number,
  maxLines: number,
): string[] {
  const paragraphs = text.trim().split(/\r?\n/);
  const lines: string[] = [];
  for (const para of paragraphs) {
    const words = para.trim().split(/\s+/).filter(Boolean);
    let current = '';
    for (const word of words) {
      const candidate = current ? `${current} ${word}` : word;
      if (ctx.measureText(candidate).width <= maxWidth || !current) {
        current = candidate;
      } else {
        lines.push(current);
        current = word;
        if (lines.length >= maxLines - 1) break;
      }
    }
    if (current && lines.length < maxLines) {
      lines.push(current);
    }
    if (lines.length >= maxLines) break;
  }
  return lines.slice(0, maxLines);
}

export function renderThumbnailToCanvas(
  ctx: CanvasRenderingContext2D,
  sourceImg: HTMLImageElement | null,
  state: ThumbnailComposerState,
  world: StageWorldConfig | null,
  includeYoutubeSafeGuides: boolean,
  cutoutImg?: HTMLImageElement | null,
): void {
  const W = 1280;
  const H = 720;

  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.filter = 'none';
  ctx.globalCompositeOperation = 'source-over';
  ctx.globalAlpha = 1;

  // 1. World backdrop gradient
  const bgStart = world?.background_hex ?? '#0f172a';
  const bgEnd = world?.gradient_hex ?? bgStart;
  const bgGrad = ctx.createLinearGradient(0, 0, W, H);
  bgGrad.addColorStop(0, bgStart);
  bgGrad.addColorStop(1, bgEnd);
  ctx.fillStyle = bgGrad;
  ctx.fillRect(0, 0, W, H);

  // 2. Source image drawn in cover 16:9 with DoF blur + contrast + saturation
  if (sourceImg && sourceImg.naturalWidth > 0 && sourceImg.naturalHeight > 0) {
    const effContrast = Math.max(0.4, Math.min(2.2, state.contrast + (world?.contrast ?? 0)));
    const effSat = Math.max(0, Math.min(2.2, state.saturation + (world?.saturation ?? 0)));
    const filters: string[] = [];
    if (state.backgroundBlurPx > 0.05) {
      filters.push(`blur(${state.backgroundBlurPx.toFixed(1)}px)`);
    }
    filters.push(`contrast(${effContrast.toFixed(2)})`);
    filters.push(`saturate(${effSat.toFixed(2)})`);
    if ((world?.warmth ?? 0) > 0.05) {
      filters.push(`sepia(${((world?.warmth ?? 0) * 0.35).toFixed(2)})`);
    }

    const scale = Math.max(W / sourceImg.naturalWidth, H / sourceImg.naturalHeight);
    const pad = state.backgroundBlurPx > 0.5 ? 1.04 : 1.0;
    const drawW = sourceImg.naturalWidth * scale * pad;
    const drawH = sourceImg.naturalHeight * scale * pad;
    const dx = (W - drawW) / 2;
    const dy = (H - drawH) / 2;

    ctx.save();
    ctx.filter = filters.join(' ');
    ctx.drawImage(sourceImg, dx, dy, drawW, drawH);
    ctx.restore();
  }

  // 3. Radial accent light halo (screen)
  if (state.lightIntensity > 0.01) {
    const lx = (state.lightX / 100) * W;
    const ly = (state.lightY / 100) * H;
    const lr = Math.max(40, (state.lightRadius / 100) * W);
    ctx.save();
    ctx.globalCompositeOperation = 'screen';
    ctx.globalAlpha = Math.max(0, Math.min(1, state.lightIntensity));
    const halo = ctx.createRadialGradient(lx, ly, 0, lx, ly, lr);
    halo.addColorStop(0, state.lightColor);
    halo.addColorStop(0.55, `${state.lightColor}55`);
    halo.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = halo;
    ctx.fillRect(0, 0, W, H);
    ctx.restore();
  }

  // 4. Radial vignette
  const effVignette = Math.max(state.vignette, world?.vignette ?? 0);
  if (effVignette > 0.01) {
    ctx.save();
    const vig = ctx.createRadialGradient(W / 2, H / 2, H * 0.25, W / 2, H / 2, W * 0.65);
    vig.addColorStop(0, 'rgba(0,0,0,0)');
    vig.addColorStop(1, `rgba(0,0,0,${Math.min(0.86, effVignette * 0.82).toFixed(2)})`);
    ctx.fillStyle = vig;
    ctx.fillRect(0, 0, W, H);
    ctx.restore();
  }

  // 5. Headline with readability gradient, stroke, shadow & optional highlight box
  const trimmedHeadline = state.headline.trim();
  if (trimmedHeadline.length > 0) {
    const anchorY = (Math.max(15, Math.min(90, state.headlineYPercent)) / 100) * H;

    // Subtle readability scrim behind text band
    ctx.save();
    const scrim = ctx.createLinearGradient(0, Math.max(0, anchorY - 210), 0, H);
    scrim.addColorStop(0, 'rgba(0,0,0,0)');
    scrim.addColorStop(0.65, 'rgba(0,0,0,0.48)');
    scrim.addColorStop(1, 'rgba(0,0,0,0.72)');
    ctx.fillStyle = scrim;
    ctx.fillRect(0, Math.max(0, anchorY - 210), W, H);
    ctx.restore();

    ctx.save();
    const fontSize = Math.max(40, Math.min(148, Math.round(state.headlineSizePx)));
    ctx.font = `900 ${fontSize}px Impact, "Segoe UI", system-ui, sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.lineJoin = 'round';
    ctx.miterLimit = 2;

    const lines = wrapHeadlineLines(ctx, trimmedHeadline.toUpperCase(), W * 0.86, 3);
    const lineHeight = fontSize * 1.08;
    const totalH = lines.length * lineHeight;

    ctx.translate(W / 2, anchorY);
    ctx.rotate((state.headlineTiltDeg * Math.PI) / 180);

    lines.forEach((line, idx) => {
      const ly = -totalH / 2 + lineHeight * (idx + 0.5);
      if (state.highlightBox) {
        const metrics = ctx.measureText(line);
        const bw = metrics.width + 44;
        const bh = fontSize * 1.02;
        ctx.save();
        ctx.fillStyle = state.accentColor;
        drawRoundedRectPath(ctx, -bw / 2, ly - bh / 2, bw, bh, 14);
        ctx.fill();
        ctx.restore();
      }
      if (cutoutImg) {
        ctx.drawImage(cutoutImg, 0, 0, W, H);
      }
      ctx.save();
      ctx.shadowColor = 'rgba(0,0,0,0.72)';
      ctx.shadowBlur = 18;
      ctx.shadowOffsetY = 8;
      ctx.lineWidth = Math.max(6, Math.round(fontSize * 0.14));
      ctx.strokeStyle = state.strokeColor;
      ctx.strokeText(line, 0, ly);
      ctx.fillStyle = state.headlineColor;
      ctx.fillText(line, 0, ly);
      ctx.restore();
    });
    ctx.restore();
  }

  // 6. Top-left badge pill
  const trimmedBadge = state.badge.trim();
  if (trimmedBadge.length > 0) {
    ctx.save();
    const label = trimmedBadge.toUpperCase();
    ctx.font = '800 30px "Segoe UI", system-ui, sans-serif';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    const textW = ctx.measureText(label).width;
    const bx = 42;
    const by = 38;
    const bw = textW + 44;
    const bh = 54;
    ctx.shadowColor = 'rgba(0,0,0,0.45)';
    ctx.shadowBlur = 12;
    ctx.shadowOffsetY = 4;
    ctx.fillStyle = state.accentColor;
    drawRoundedRectPath(ctx, bx, by, bw, bh, 12);
    ctx.fill();
    ctx.shadowBlur = 0;
    ctx.shadowOffsetY = 0;
    ctx.fillStyle = '#09090b';
    ctx.fillText(label, bx + 22, by + bh / 2 + 1);
    ctx.restore();
  }

  // 7. Preview-only YouTube duration safe-zone guide (NEVER exported)
  if (includeYoutubeSafeGuides) {
    ctx.save();
    const gx = W - 190;
    const gy = H - 76;
    const gw = 166;
    const gh = 52;
    ctx.fillStyle = 'rgba(0, 0, 0, 0.58)';
    drawRoundedRectPath(ctx, gx, gy, gw, gh, 8);
    ctx.fill();
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.8)';
    ctx.lineWidth = 2;
    ctx.setLineDash([6, 4]);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.font = '700 20px "Segoe UI", system-ui, sans-serif';
    ctx.fillStyle = '#f8fafc';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText('00:00 YouTube', gx + gw / 2, gy + gh / 2);
    ctx.restore();
  }

  ctx.restore();
}
