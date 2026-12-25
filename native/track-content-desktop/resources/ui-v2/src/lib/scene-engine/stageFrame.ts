/** État complet d’une image de la scène : fond, médias, chemin GPU ou CSS, calques DOM. */
import type { ExtendedComposition } from '../studio/studioTypes';
import { evaluateEffectiveGradeAtTime } from '../studio/visualFxWebgl2';
import { describeOverlays, mediaVignetteNode, type DescribeOptions, type StageNode } from './domOverlayMarkup';
import {
  activeMedia,
  fittedRect,
  frameNeedsGpu,
  gpuCanvasZIndex,
  overlaySplitsMedia,
  primaryMedia,
  type StageMedia,
} from './gpuFrame';
import { fitModeForClip, mediaScale, trackZIndex } from './layerStyles';
import { evaluateAnimatedProperty, evaluateEffectiveClipTransform } from './stageEval';
import { STAGE_BACKGROUND } from './stageTheme';

export interface StageFrame {
  media: StageMedia[];
  primary: StageMedia | null;
  background: { mode: 'none' | 'blur' | 'solid'; color: string };
  gpu: boolean;
  canvasZ: number;
  backdrop: StageNode | null;
  nodes: StageNode[];
}

/**
 * Premier microseconde entière de l’image `frame`. L’arrondi supérieur rend un clip visible dès
 * son image de départ, que sa borne ait été arrondie vers le haut ou vers le bas.
 */
export function frameTimeUs(frame: number, fpsNum: number, fpsDen: number): number {
  return Math.ceil((frame * 1_000_000 * Math.max(1, fpsDen)) / Math.max(1, fpsNum) - 1e-6);
}

export function backgroundOf(comp: ExtendedComposition, primary: StageMedia | null): StageFrame['background'] {
  const mode = primary ? String(comp.canvas_background_modes?.[primary.clipId] ?? 'none').toLowerCase().replace(/_/g, '') : 'none';
  if (mode === 'blur') return { mode: 'blur', color: STAGE_BACKGROUND };
  if (mode === 'solidcolor' && primary) {
    return { mode: 'solid', color: comp.canvas_background_colors?.[primary.clipId] ?? '#0b2030' };
  }
  return { mode: 'none', color: STAGE_BACKGROUND };
}

export function describeStage(comp: ExtendedComposition, timeUs: number, options: DescribeOptions): StageFrame {
  const media = activeMedia(comp, timeUs, options.soloTrackIds);
  const primary = primaryMedia(media);
  const overlays = describeOverlays(comp, timeUs, options);
  const canvasZ = gpuCanvasZIndex(comp, media, timeUs);
  const vignette = mediaVignetteNode(comp, media.filter((entry) => !entry.extended).map((entry) => entry.clipId), canvasZ);
  const nodes = overlays.filter((node) => node.key !== 'world');
  return {
    media,
    primary,
    background: backgroundOf(comp, primary),
    gpu: frameNeedsGpu(comp, media, timeUs, options.maskOverride) && !overlaySplitsMedia(comp, media, nodes, timeUs),
    canvasZ,
    backdrop: overlays.find((node) => node.key === 'world') ?? null,
    // Le vignettage touche les médias : il précède les calques posés à la même profondeur.
    nodes: vignette ? [vignette, ...nodes] : nodes,
  };
}

/**
 * Vignettage d’étalonnage du plan que FFmpeg dessine sous l’overlay (classe B). Dix-sept paliers
 * suivent le `smoothstep(0.35, 0.85)` du shader ; la teinte noire équivaut à sa multiplication.
 */
export function gradeVignetteNode(comp: ExtendedComposition, clipId: string, timeUs: number): StageNode | null {
  const clip = [...comp.video_clips, ...comp.image_clips].find((entry) => entry.clip_id === clipId);
  const strength = Math.min(1, Math.max(0, evaluateEffectiveGradeAtTime(comp, clipId, timeUs)?.vignette ?? 0));
  if (!clip || strength <= 0.0001) return null;
  const asset = comp.assets.find((entry) => entry.asset_id === clip.asset_id);
  const fit = fitModeForClip(comp, clipId);
  const [x, y, w, h] = fit === 'cover' ? [0, 0, 1, 1] : fittedRect(comp.width, comp.height, asset?.width ?? 0, asset?.height ?? 0, fit);
  const stops = Array.from({ length: 17 }, (_, i) => {
    const d = 0.35 + (0.5 * i) / 16;
    const k = i / 16;
    return `rgba(0,0,0,${(k * k * (3 - 2 * k) * strength * 0.65).toFixed(4)}) ${(d * 100).toFixed(2)}%`;
  });
  const localUs = Math.max(0, timeUs - clip.start_us);
  const transform = evaluateEffectiveClipTransform(comp, clipId, localUs, timeUs, (id, prop, t) => evaluateAnimatedProperty(comp, id, prop, t));
  const scale = mediaScale(comp, clipId, localUs, clip.duration_us, transform);
  return {
    key: 'grade-vignette',
    clipId: null,
    kind: 'decor',
    className: 'stage-grade-vignette',
    style: `position:absolute;inset:0;pointer-events:none;z-index:${trackZIndex(comp, clip.track_id)};transform:scale(${Math.abs(scale.x).toFixed(5)},${scale.y.toFixed(5)});`,
    html: `<div style="position:absolute;left:${x * 100}%;top:${y * 100}%;width:${w * 100}%;height:${h * 100}%;background:radial-gradient(ellipse 100% 100% at center,${stops.join(',')})"></div>`,
  };
}
