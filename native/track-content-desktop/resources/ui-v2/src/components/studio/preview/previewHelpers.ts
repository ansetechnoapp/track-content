import type { AudioClipPlaybackSpec } from '../../../lib/audioEngine';
import { formatTimecode, type ExtendedComposition, type TextTreatmentEntry } from '../../../lib/studio.svelte';
import type { StageLight, StageWorldConfig, TextClipBoxStyle } from '../../../lib/types';
import { evaluateStageLightAt } from '../motion-workspace/motionStageWorldsHelpers';

export type FramingMode = 'fit' | 'fill' | 'blur' | 'solid_color';

export function boxStyleCss(box: TextClipBoxStyle | null | undefined, scale: number): string {
  if (!box) return '';
  const parts: string[] = [];
  if (box.background_color_hex) parts.push(`background:${box.background_color_hex};`);
  if (box.border_color_hex) {
    const bw = Math.max(1, (box.border_width_px ?? 2) * scale);
    parts.push(`border:${bw}px solid ${box.border_color_hex};`);
  }
  if (box.corner_radius_px != null) {
    parts.push(`border-radius:${Math.max(2, box.corner_radius_px * scale)}px;`);
  }
  if (box.padding_x_px != null || box.padding_y_px != null) {
    const px = Math.max(4, (box.padding_x_px ?? 12) * scale);
    const py = Math.max(2, (box.padding_y_px ?? 6) * scale);
    parts.push(`padding:${py}px ${px}px;`);
  }
  if (box.width_percent != null) parts.push(`width:${box.width_percent}%;`);
  if (box.height_percent != null) parts.push(`min-height:${box.height_percent}%;`);
  return parts.join(' ');
}

export function isVisualFramingClip(comp: ExtendedComposition | null, clipId: string): boolean {
  if (!comp || !clipId) return false;
  return (
    comp.video_clips.some((c) => c.clip_id === clipId) ||
    comp.image_clips.some((c) => c.clip_id === clipId) ||
    comp.quiz_clips.some((c) => c.clip_id === clipId)
  );
}

export function resolveFramingTargetIds(
  comp: ExtendedComposition | null,
  selectedClipId: string | null,
): string[] {
  if (!comp) return [];
  if (selectedClipId && isVisualFramingClip(comp, selectedClipId)) {
    return [selectedClipId];
  }
  return [
    ...comp.video_clips.map((c) => c.clip_id),
    ...comp.image_clips.map((c) => c.clip_id),
    ...comp.quiz_clips.map((c) => c.clip_id),
  ];
}

export function framingModeForClip(comp: ExtendedComposition | null, clipId: string): FramingMode {
  if (!comp || !clipId) return 'fit';
  const bg = String(comp.canvas_background_modes?.[clipId] ?? 'none').toLowerCase();
  if (bg === 'solidcolor' || bg === 'solid_color') return 'solid_color';
  const fit = String(
    comp.visual_fit_modes?.[clipId] ?? comp.video_fit_modes?.[clipId] ?? 'contain',
  ).toLowerCase();
  if (fit === 'cover') return 'fill';
  if (bg === 'blur') return 'blur';
  return 'fit';
}

export function fitModeForClip(comp: ExtendedComposition | null, clipId: string): 'contain' | 'cover' {
  if (!comp || !clipId) return 'contain';
  const fit = String(
    comp.visual_fit_modes?.[clipId] ?? comp.video_fit_modes?.[clipId] ?? 'contain',
  ).toLowerCase();
  return fit === 'cover' ? 'cover' : 'contain';
}

export function isClipTrackLocked(comp: ExtendedComposition | null, clipId: string): boolean {
  if (!comp || !clipId) return false;
  const trackId =
    comp.video_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.image_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.quiz_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.text_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.graphic_clips?.find((c) => c.clip_id === clipId)?.track_id ??
    comp.audio_clips?.find((c) => c.clip_id === clipId)?.track_id;
  if (!trackId) return false;
  const track = comp.tracks?.find((t) => t.track_id === trackId);
  return Boolean(track?.locked);
}

export function buildAudioPlaybackSpecs(
  comp: ExtendedComposition | null,
  resolveUrl: (path: string) => string,
): AudioClipPlaybackSpec[] {
  if (!comp?.audio_clips?.length) return [];
  const disabled = new Set(comp.disabled_clip_ids ?? []);
  const mutedTracks = new Set(
    (comp.tracks ?? []).filter((t) => t.muted).map((t) => t.track_id),
  );
  const assetsById = new Map((comp.assets ?? []).map((a) => [a.asset_id, a]));
  const specs: AudioClipPlaybackSpec[] = [];

  for (const clip of comp.audio_clips) {
    if (disabled.has(clip.clip_id) || mutedTracks.has(clip.track_id)) continue;
    const asset = assetsById.get(clip.asset_id);
    if (!asset || asset.missing || !asset.path) continue;

    const muted = clip.gain <= 0.0001;
    const gainDb = muted ? -100 : 20 * Math.log10(clip.gain);
    const kind = (clip.kind ?? '').toLowerCase();
    let bus: 'voice' | 'music' | 'effects' = 'music';
    if (kind.includes('voice') || kind.includes('voix')) bus = 'voice';
    else if (kind.includes('sfx') || kind.includes('effect') || kind.includes('bruit')) bus = 'effects';

    specs.push({
      id: clip.clip_id,
      assetId: clip.asset_id,
      url: resolveUrl(asset.path),
      startUs: clip.start_us,
      endUs: clip.start_us + clip.duration_us,
      sourceStartUs: clip.source_in_us,
      gainDb,
      fadeInUs: clip.fade_in_us,
      fadeOutUs: clip.fade_out_us,
      muted,
      bus,
    });
  }
  return specs;
}

const VALID_BLEND_MODES = new Set([
  'normal',
  'multiply',
  'screen',
  'overlay',
  'darken',
  'lighten',
  'color-dodge',
  'color-burn',
  'hard-light',
  'soft-light',
  'difference',
  'exclusion',
  'hue',
  'saturation',
  'color',
  'luminosity',
]);

export function computeClipEffectsStyle(
  comp: ExtendedComposition | null,
  clipId: string,
): { filter: string; mixBlendMode: string; vignetteIntensity: number } {
  const filters: string[] = [];
  let vignetteIntensity = 0;

  if (comp && clipId) {
    const effects = comp.clip_effects?.[clipId] ?? [];
    for (const effect of effects) {
      if (effect.enabled === false) continue;
      const kind = String(effect.kind ?? '').toLowerCase().replace(/[^a-z0-9]/g, '');
      const k = Math.max(0, Math.min(1, effect.intensity ?? 0.5));
      if (kind === 'blur' || kind === 'gaussianblur') {
        filters.push(`blur(${(k * 18).toFixed(1)}px)`);
      } else if (kind === 'brightness' || kind === 'exposure') {
        filters.push(`brightness(${(1 + (k - 0.5) * 1.2).toFixed(2)})`);
      } else if (kind === 'contrast') {
        filters.push(`contrast(${(1 + (k - 0.5) * 1.2).toFixed(2)})`);
      } else if (kind === 'saturation' || kind === 'saturate' || kind === 'colorboost') {
        filters.push(`saturate(${(k * 2).toFixed(2)})`);
      } else if (kind === 'coloradjust') {
        filters.push(`contrast(${(1 + k * 0.16).toFixed(2)}) saturate(${(1 + k * 0.18).toFixed(2)})`);
      } else if (kind === 'grayscale' || kind === 'monochrome' || kind === 'blackandwhite') {
        filters.push(`grayscale(${k.toFixed(2)})`);
      } else if (kind === 'sepia' || kind === 'warm' || kind === 'warmth' || kind === 'vintage') {
        filters.push(`sepia(${(k * 0.85).toFixed(2)})`);
      } else if (kind === 'huerotate' || kind === 'hue' || kind === 'tint') {
        filters.push(`hue-rotate(${Math.round((k - 0.5) * 360)}deg)`);
      } else if (kind === 'invert') {
        filters.push(`invert(${k.toFixed(2)})`);
      } else if (kind === 'shadow' || kind === 'dropshadow') {
        filters.push(
          `drop-shadow(0 ${Math.round(4 + k * 12)}px ${Math.round(8 + k * 20)}px rgba(0,0,0,${(0.35 + k * 0.5).toFixed(2)}))`,
        );
      } else if (kind === 'glow' || kind === 'bloom') {
        filters.push(
          `drop-shadow(0 0 ${Math.round(6 + k * 22)}px rgba(34,184,207,${(0.35 + k * 0.55).toFixed(2)}))`,
        );
      } else if (kind === 'vignette') {
        vignetteIntensity = Math.max(vignetteIntensity, k);
      }
    }

    if (comp.clip_visual_variations?.[clipId]?.subtle_look) {
      filters.push('contrast(1.06) saturate(1.08)');
    }
  }

  const rawBlend = String(comp?.clip_blend_modes?.[clipId] ?? 'normal')
    .toLowerCase()
    .replace(/_/g, '-');
  const mixBlendMode = VALID_BLEND_MODES.has(rawBlend) ? rawBlend : 'normal';

  return {
    filter: filters.length > 0 ? filters.join(' ') : 'none',
    mixBlendMode,
    vignetteIntensity,
  };
}

export function computeSlowZoomScale(
  comp: ExtendedComposition | null,
  clipId: string,
  localUs: number,
  durationUs: number,
): number {
  if (comp?.clip_visual_variations?.[clipId]?.slow_zoom && durationUs > 0) {
    return 1 + 0.08 * Math.max(0, Math.min(1, localUs / durationUs));
  }
  return 1;
}

export function parseTimecodeToUs(raw: string, fps: number): number | null {
  const s = raw.trim();
  if (!s) return null;
  const safeFps = Math.max(1, fps || 30);

  const frameMatch = s.match(/^#?(\d+)f$/i) ?? s.match(/^#(\d+)$/) ?? s.match(/^img\s+(\d+)$/i);
  if (frameMatch) {
    const n = Number(frameMatch[1]);
    if (!Number.isFinite(n)) return null;
    const zeroBased = /^img\s+/i.test(s) ? Math.max(0, n - 1) : Math.max(0, n);
    return Math.round((zeroBased / safeFps) * 1_000_000);
  }

  const hmsMatch = s.match(/^(\d+):(\d{1,2}):(\d{1,2})(?:[.:](\d{1,3}))?$/);
  if (hmsMatch) {
    const h = Number(hmsMatch[1]);
    const m = Number(hmsMatch[2]);
    const sec = Number(hmsMatch[3]);
    const frac = hmsMatch[4] ?? '';
    if (m >= 60 || sec >= 60) return null;
    let extraUs = 0;
    if (frac.length === 3) extraUs = Number(frac) * 1000;
    else if (frac.length > 0) extraUs = Math.round((Number(frac) / safeFps) * 1_000_000);
    return (h * 3600 + m * 60 + sec) * 1_000_000 + extraUs;
  }

  const msMatch = s.match(/^(\d+):(\d{1,2})(?:\.(\d{1,3}))?$/);
  if (msMatch) {
    const m = Number(msMatch[1]);
    const sec = Number(msMatch[2]);
    const frac = msMatch[3] ?? '';
    if (sec >= 60) return null;
    let extraUs = 0;
    if (frac.length === 3) extraUs = Number(frac) * 1000;
    else if (frac.length === 2) extraUs = Math.round((Number(frac) / safeFps) * 1_000_000);
    else if (frac.length === 1) extraUs = Number(frac) * 100_000;
    return (m * 60 + sec) * 1_000_000 + extraUs;
  }

  if (/^\d+(?:\.\d+)?$/.test(s)) {
    const seconds = Number(s);
    if (!Number.isFinite(seconds) || seconds < 0) return null;
    return Math.round(seconds * 1_000_000);
  }

  return null;
}

export function formatTimecodeDisplay(us: number, fps: number, mode: 'timecode' | 'frames'): string {
  const safeUs = Math.max(0, us);
  const safeFps = Math.max(1, fps || 30);
  if (mode === 'frames') {
    return `Img ${Math.floor((safeUs / 1_000_000) * safeFps) + 1}`;
  }
  if (safeUs >= 3_600_000_000) {
    const totalSeconds = Math.floor(safeUs / 1_000_000);
    const hours = Math.floor(totalSeconds / 3600);
    const mins = Math.floor((totalSeconds % 3600) / 60);
    const secs = totalSeconds % 60;
    const frames = Math.floor(((safeUs % 1_000_000) / 1_000_000) * safeFps);
    return `${String(hours).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(frames).padStart(2, '0')}`;
  }
  return formatTimecode(safeUs, safeFps);
}

export interface CompositeCaptureVisualLayer {
  clipId: string;
  kind: 'video' | 'image';
  element: HTMLVideoElement | HTMLImageElement | null;
  fitMode: 'contain' | 'cover';
  posX: number;
  posY: number;
  scaleX: number;
  scaleY: number;
  rotationDeg: number;
  opacity: number;
  flipX: boolean;
  filter: string;
  mixBlendMode: string;
}

export interface CompositeCaptureGraphicLayer {
  clipId: string;
  label: string;
  xPercent?: number;
  yPercent?: number;
  colorHex?: string;
  style?: TextClipBoxStyle | null;
  posX: number;
  posY: number;
  scaleX: number;
  scaleY: number;
  rotationDeg: number;
  opacity: number;
}

export interface CompositeCaptureTextLayer {
  clipId: string;
  text: string;
  xPercent?: number;
  yPercent?: number;
  fontSizePx?: number;
  bold?: boolean;
  colorHex?: string;
  align?: string;
  style?: TextClipBoxStyle | null;
  posX: number;
  posY: number;
  scaleX: number;
  scaleY: number;
  rotationDeg: number;
  opacity: number;
}

export interface CompositeCaptureQuizLayer {
  clipId: string;
  question: string;
  backgroundColor?: string;
  accentColor?: string;
}

export interface CompositeCaptureOptions {
  comp: ExtendedComposition;
  previewQuality: 'full' | 'half' | 'quarter';
  solidColor?: string | null;
  blurBgElement?: HTMLVideoElement | HTMLImageElement | null;
  visualLayers: CompositeCaptureVisualLayer[];
  graphicLayers: CompositeCaptureGraphicLayer[];
  textLayers: CompositeCaptureTextLayer[];
  quizLayers: CompositeCaptureQuizLayer[];
  vignetteIntensity: number;
  stageWorld?: StageWorldConfig | null;
  stageLights?: StageLight[];
  playheadFrame?: number;
}

function drawFittedMedia(
  ctx: CanvasRenderingContext2D,
  el: HTMLVideoElement | HTMLImageElement,
  w: number,
  h: number,
  fitMode: 'contain' | 'cover',
): void {
  const mw = el instanceof HTMLVideoElement ? el.videoWidth : el.naturalWidth;
  const mh = el instanceof HTMLVideoElement ? el.videoHeight : el.naturalHeight;
  if (!mw || !mh) return;
  const scale = fitMode === 'cover' ? Math.max(w / mw, h / mh) : Math.min(w / mw, h / mh);
  const dw = mw * scale;
  const dh = mh * scale;
  ctx.drawImage(el, (w - dw) / 2, (h - dh) / 2, dw, dh);
}

function drawRoundedRectPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  const rad = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.arcTo(x + w, y, x + w, y + h, rad);
  ctx.arcTo(x + w, y + h, x, y + h, rad);
  ctx.arcTo(x, y + h, x, y, rad);
  ctx.arcTo(x, y, x + w, y, rad);
  ctx.closePath();
}

function toCanvasCompositeOp(blendMode: string | undefined): GlobalCompositeOperation {
  if (!blendMode || blendMode === 'normal') return 'source-over';
  return VALID_BLEND_MODES.has(blendMode)
    ? (blendMode as GlobalCompositeOperation)
    : 'source-over';
}

export function renderCompositeFrameToPng(opts: CompositeCaptureOptions): string | null {
  const { comp, previewQuality } = opts;
  const maxW = previewQuality === 'quarter' ? 480 : previewQuality === 'half' ? 960 : 1920;
  const scaledW =
    previewQuality === 'quarter'
      ? Math.round(comp.width / 4)
      : previewQuality === 'half'
        ? Math.round(comp.width / 2)
        : comp.width;
  const targetW = Math.max(2, Math.min(maxW, scaledW));
  const targetH = Math.max(2, Math.round((targetW * comp.height) / Math.max(1, comp.width)));

  const canvas = document.createElement('canvas');
  canvas.width = targetW;
  canvas.height = targetH;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;

  ctx.fillStyle = opts.solidColor || '#0d0f14';
  ctx.fillRect(0, 0, targetW, targetH);

  if (opts.blurBgElement) {
    ctx.save();
    ctx.filter = 'blur(22px) brightness(0.65)';
    drawFittedMedia(ctx, opts.blurBgElement, targetW, targetH, 'cover');
    ctx.restore();
    ctx.filter = 'none';
  }

  if (opts.stageWorld) {
    const w = opts.stageWorld;
    const alpha = Math.max(0, Math.min(1, 1 - (w.blend_with_original ?? 0)));
    if (alpha > 0) {
      ctx.save();
      ctx.globalAlpha = alpha;
      const bgGrad = ctx.createLinearGradient(0, 0, targetW, targetH);
      bgGrad.addColorStop(0, w.background_hex);
      bgGrad.addColorStop(1, w.gradient_hex || w.background_hex);
      ctx.fillStyle = bgGrad;
      ctx.fillRect(0, 0, targetW, targetH);
      ctx.restore();
    }
  }

  for (const layer of opts.visualLayers) {
    if (!layer.element) continue;
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, layer.opacity));
    ctx.filter = layer.filter && layer.filter !== 'none' ? layer.filter : 'none';
    ctx.globalCompositeOperation = toCanvasCompositeOp(layer.mixBlendMode);
    ctx.translate(
      targetW / 2 + (layer.posX / 100) * targetW,
      targetH / 2 + (layer.posY / 100) * targetH,
    );
    ctx.rotate((layer.rotationDeg * Math.PI) / 180);
    ctx.scale((layer.flipX ? -1 : 1) * layer.scaleX, layer.scaleY);
    ctx.translate(-targetW / 2, -targetH / 2);
    drawFittedMedia(ctx, layer.element, targetW, targetH, layer.fitMode);
    ctx.restore();
  }
  ctx.filter = 'none';
  ctx.globalCompositeOperation = 'source-over';

  const uiScale = targetW / Math.max(1, comp.width);

  for (const g of opts.graphicLayers) {
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, g.opacity));
    const gx = ((g.xPercent ?? 50) / 100) * targetW + (g.posX / 100) * targetW;
    const gy = ((g.yPercent ?? 50) / 100) * targetH + (g.posY / 100) * targetH;
    ctx.translate(gx, gy);
    ctx.rotate((g.rotationDeg * Math.PI) / 180);
    ctx.scale(g.scaleX, g.scaleY);
    const st = g.style;
    const boxW = st?.width_percent ? (st.width_percent / 100) * targetW : Math.min(targetW * 0.7, 260 * uiScale);
    const boxH = st?.height_percent ? (st.height_percent / 100) * targetH : 44 * uiScale;
    const radius = (st?.corner_radius_px ?? 6) * uiScale;
    drawRoundedRectPath(ctx, -boxW / 2, -boxH / 2, boxW, boxH, radius);
    ctx.fillStyle = st?.background_color_hex || 'rgba(20, 24, 34, 0.78)';
    ctx.fill();
    if (st?.border_color_hex || !st?.background_color_hex) {
      ctx.strokeStyle = st?.border_color_hex || 'rgba(255, 255, 255, 0.22)';
      ctx.lineWidth = Math.max(1, (st?.border_width_px ?? 1) * uiScale);
      ctx.stroke();
    }
    if (g.label) {
      ctx.fillStyle = g.colorHex || '#f2f5fa';
      ctx.font = `600 ${Math.max(10, Math.round(14 * uiScale))}px sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(g.label, 0, 0, Math.max(20, boxW - 12 * uiScale));
    }
    ctx.restore();
  }

  for (const t of opts.textLayers) {
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, t.opacity));
    const st = t.style;
    const x = ((t.xPercent ?? 50) / 100) * targetW + (t.posX / 100) * targetW;
    const y = ((t.yPercent ?? 80) / 100) * targetH + (t.posY / 100) * targetH;
    ctx.translate(x, y);
    ctx.rotate((t.rotationDeg * Math.PI) / 180);
    ctx.scale(t.scaleX, t.scaleY);

    const fontSize = Math.max(10, Math.round((t.fontSizePx ?? 44) * uiScale));
    ctx.font = `${t.bold ? '700' : '500'} ${fontSize}px sans-serif`;
    const lines = (t.text || '').split(/\r?\n/);
    const lineHeight = fontSize * 1.25;
    const padX = (st?.padding_x_px ?? 18) * uiScale;
    const padY = (st?.padding_y_px ?? 10) * uiScale;
    const maxLineW = Math.max(...lines.map((ln) => ctx.measureText(ln).width), 40 * uiScale);
    const boxW = maxLineW + padX * 2;
    const boxH = lines.length * lineHeight + padY * 2;
    const radius = (st?.corner_radius_px ?? 4) * uiScale;

    if (st?.background_color_hex) {
      drawRoundedRectPath(ctx, -boxW / 2, -boxH / 2, boxW, boxH, radius);
      ctx.fillStyle = st.background_color_hex;
      ctx.fill();
    }
    if (st?.border_color_hex && (st.border_width_px ?? 0) > 0) {
      drawRoundedRectPath(ctx, -boxW / 2, -boxH / 2, boxW, boxH, radius);
      ctx.strokeStyle = st.border_color_hex;
      ctx.lineWidth = Math.max(1, (st.border_width_px ?? 1) * uiScale);
      ctx.stroke();
    }
    ctx.fillStyle = t.colorHex || '#ffffff';
    ctx.textAlign = (t.align as CanvasTextAlign) || 'center';
    ctx.textBaseline = 'middle';
    if (!st?.background_color_hex) {
      ctx.shadowColor = 'rgba(0,0,0,0.65)';
      ctx.shadowBlur = 6 * uiScale;
    }
    const startY = -((lines.length - 1) * lineHeight) / 2;
    lines.forEach((ln, idx) => {
      ctx.fillText(ln, 0, startY + idx * lineHeight);
    });
    ctx.restore();
  }

  for (const q of opts.quizLayers) {
    ctx.save();
    const boxW = Math.min(targetW * 0.78, 520 * uiScale);
    const boxH = 90 * uiScale;
    const bx = (targetW - boxW) / 2;
    const by = (targetH - boxH) / 2;
    const accent = q.accentColor || '#22b8cf';
    drawRoundedRectPath(ctx, bx, by, boxW, boxH, 10 * uiScale);
    ctx.fillStyle = q.backgroundColor || '#121822';
    ctx.fill();
    ctx.strokeStyle = accent;
    ctx.lineWidth = Math.max(1.5, 2 * uiScale);
    ctx.stroke();
    ctx.fillStyle = accent;
    ctx.font = `700 ${Math.max(10, Math.round(12 * uiScale))}px sans-serif`;
    ctx.textAlign = 'center';
    ctx.fillText('QUIZ', targetW / 2, by + 26 * uiScale);
    ctx.fillStyle = '#f2f5fa';
    ctx.font = `600 ${Math.max(12, Math.round(18 * uiScale))}px sans-serif`;
    ctx.fillText(q.question, targetW / 2, by + 58 * uiScale, boxW - 24 * uiScale);
    ctx.restore();
  }

  const effectiveVignette = Math.max(opts.vignetteIntensity, opts.stageWorld?.vignette ?? 0);
  if (effectiveVignette > 0) {
    const grad = ctx.createRadialGradient(
      targetW / 2,
      targetH / 2,
      Math.min(targetW, targetH) * 0.25,
      targetW / 2,
      targetH / 2,
      Math.max(targetW, targetH) * 0.72,
    );
    grad.addColorStop(0, 'rgba(0,0,0,0)');
    grad.addColorStop(1, `rgba(0,0,0,${Math.min(0.85, effectiveVignette * 0.75).toFixed(2)})`);
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, targetW, targetH);
  }

  const lights = (opts.stageLights ?? []).filter((l) => l.enabled !== false);
  const frame = opts.playheadFrame ?? 0;
  for (const light of lights) {
    const [lx, ly, li, lr] = evaluateStageLightAt(light, frame);
    if (li <= 0) continue;
    const cx = (lx / 100) * targetW;
    const cy = (ly / 100) * targetH;
    const rad = (lr / 100) * Math.max(targetW, targetH);
    ctx.save();
    ctx.globalCompositeOperation =
      light.blend_mode === 'add'
        ? 'lighter'
        : light.blend_mode === 'overlay'
          ? 'overlay'
          : light.blend_mode === 'soft_light'
            ? 'soft-light'
            : 'screen';
    ctx.globalAlpha = Math.max(0, Math.min(1, li));
    const lg = ctx.createRadialGradient(cx, cy, 0, cx, cy, Math.max(1, rad));
    lg.addColorStop(0, light.color_hex);
    lg.addColorStop(Math.max(0.05, Math.min(0.95, 1 - light.softness * 0.5)), `${light.color_hex}66`);
    lg.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = lg;
    ctx.fillRect(0, 0, targetW, targetH);
    ctx.restore();
  }

  try {
    return canvas.toDataURL('image/png');
  } catch {
    return null;
  }
}

export function buildTextTreatmentCss(
  treatment: TextTreatmentEntry | null | undefined,
  scale: number,
): string {
  if (!treatment) return '';
  const parts: string[] = [];
  const cleanFamily = treatment.font_family?.trim().replace(/["';]/g, '');
  if (cleanFamily && cleanFamily !== 'Système') {
    parts.push(`font-family: "${cleanFamily}", sans-serif;`);
  }
  if (treatment.font_weight != null) {
    parts.push(`font-weight: ${treatment.font_weight};`);
  }
  if (treatment.letter_spacing_px != null) {
    parts.push(`letter-spacing: ${(treatment.letter_spacing_px * scale).toFixed(2)}px;`);
  }
  if (treatment.line_height != null) {
    parts.push(`line-height: ${treatment.line_height};`);
  }
  if (treatment.max_width_percent != null) {
    parts.push(`max-width: ${treatment.max_width_percent}%;`);
  }
  parts.push(treatment.wrap === false ? 'white-space: nowrap;' : 'white-space: pre-wrap;');
  if (treatment.outline && treatment.outline.width_px > 0) {
    parts.push(
      `-webkit-text-stroke: ${Math.max(0.5, treatment.outline.width_px * scale).toFixed(2)}px ${treatment.outline.color_hex}; paint-order: stroke fill;`,
    );
  }
  if (treatment.shadow) {
    parts.push(
      `text-shadow: ${(treatment.shadow.offset_x_px * scale).toFixed(1)}px ${(treatment.shadow.offset_y_px * scale).toFixed(1)}px ${(treatment.shadow.blur_px * scale).toFixed(1)}px ${treatment.shadow.color_hex};`,
    );
  }
  if (treatment.background) {
    parts.push(
      `background: ${treatment.background.color_hex}; padding: ${Math.max(2, treatment.background.padding_y_px * scale).toFixed(1)}px ${Math.max(4, treatment.background.padding_x_px * scale).toFixed(1)}px; border-radius: ${Math.max(2, treatment.background.radius_px * scale).toFixed(1)}px;`,
    );
  }
  if (treatment.frame && treatment.frame.width_px > 0) {
    parts.push(
      `outline: ${Math.max(1, treatment.frame.width_px * scale).toFixed(1)}px solid ${treatment.frame.color_hex}; outline-offset: ${Math.max(1, treatment.frame.padding_px * 0.25 * scale).toFixed(1)}px; border-radius: ${Math.max(2, treatment.frame.radius_px * scale).toFixed(1)}px;`,
    );
  }
  return parts.join(' ');
}
