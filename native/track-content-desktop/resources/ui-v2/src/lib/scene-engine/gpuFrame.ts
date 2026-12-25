/**
 * Médias actifs, choix « GPU ou CSS » et géométrie des couches du compositeur.
 * L’aperçu et l’export prennent ici la même décision à partir des mêmes nombres.
 */
import type { ExtendedComposition } from '../studio/studioTypes';
import {
  activeTransitionsAt,
  clipTransitions,
  evaluateEffectiveGradeAtTime,
  type ColorGradeSpec,
} from '../studio/visualFxWebgl2';
import type { CompositorLayer, CompositorTransition } from '../studio/webgl2Compositor';
import type { CompositionClipMask } from '../types';
import type { StageNode } from './domOverlayMarkup';
import {
  evaluateLayer,
  fitModeForClip,
  mediaScale,
  type AdjustTransform,
  type LayerState,
} from './layerStyles';
import { finiteOr } from './vectorRig';

export interface StageMedia {
  kind: 'video' | 'image';
  clipId: string;
  trackId: string;
  trackIndex: number;
  assetId: string;
  path: string;
  startUs: number;
  durationUs: number;
  sourceInUs: number;
  /** Plan maintenu hors de sa plage par une transition : visible, mais muet et non sélectionnable. */
  extended: boolean;
}

/** Médias à dessiner à `timeUs`, du fond vers l’avant. */
export function activeMedia(comp: ExtendedComposition, timeUs: number, soloTrackIds?: ReadonlySet<string>): StageMedia[] {
  const disabled = new Set(comp.disabled_clip_ids ?? []);
  const order = new Map(comp.tracks.map((track, index) => [track.track_id, { index, visible: track.visible }]));
  const partners = new Set<string>();
  if (clipTransitions(comp).length > 0) {
    for (const tr of activeTransitionsAt(comp, timeUs)) partners.add(tr.fromClipId).add(tr.toClipId);
  }
  const out: StageMedia[] = [];
  const push = (kind: 'video' | 'image', clip: { clip_id: string; asset_id: string; track_id: string; start_us: number; duration_us: number }, sourceInUs: number) => {
    const track = order.get(clip.track_id);
    if (disabled.has(clip.clip_id) || !track?.visible || clip.duration_us <= 0) return;
    if (soloTrackIds?.size && !soloTrackIds.has(clip.track_id)) return;
    const inside = timeUs >= clip.start_us && timeUs < clip.start_us + clip.duration_us;
    if (!inside && !partners.has(clip.clip_id)) return;
    const asset = comp.assets.find((entry) => entry.asset_id === clip.asset_id);
    if (!asset?.path) return;
    out.push({
      kind,
      clipId: clip.clip_id,
      trackId: clip.track_id,
      trackIndex: track.index,
      assetId: clip.asset_id,
      path: asset.path,
      startUs: clip.start_us,
      durationUs: clip.duration_us,
      sourceInUs,
      extended: !inside,
    });
  };
  for (const clip of comp.video_clips) push('video', clip, clip.source_in_us);
  for (const clip of comp.image_clips) push('image', clip, 0);
  return out.sort((a, b) => b.trackIndex - a.trackIndex);
}

/** Média dont dépend le fond (flou ou uni) : le plus en avant dans sa propre plage. */
export function primaryMedia(media: StageMedia[]): StageMedia | null {
  return media.filter((entry) => !entry.extended).at(-1) ?? media.at(-1) ?? null;
}

export function mediaSourceSeconds(comp: ExtendedComposition, media: StageMedia, timeUs: number): number {
  const rate = comp.video_playback_rates?.[media.clipId] ?? 1;
  return Math.max(0, ((timeUs - media.startUs) * rate + media.sourceInUs) / 1_000_000);
}

function gradeIsVisible(grade: ColorGradeSpec | null): boolean {
  if (!grade) return false;
  const values = [grade.exposure, grade.contrast, grade.saturation, grade.temperature, grade.highlights, grade.shadows, grade.vignette, grade.fade];
  return values.some((value) => Math.abs(value ?? 0) > 1e-4);
}

/** Vrai dès qu’un effet n’a pas d’équivalent CSS exact. */
export function frameNeedsGpu(comp: ExtendedComposition, media: StageMedia[], timeUs: number, maskOverride?: { clipId: string; mask: CompositionClipMask } | null): boolean {
  if (media.length === 0) return false;
  if (activeTransitionsAt(comp, timeUs).length > 0) return true;
  return media.some((entry) => {
    if (gradeIsVisible(evaluateEffectiveGradeAtTime(comp, entry.clipId, timeUs))) return true;
    const state = evaluateLayer({ comp, clipId: entry.clipId, trackId: entry.trackId, startUs: entry.startUs, timeUs, maskOverride });
    return state.blendMode !== 'normal' || (state.mask?.feather_px ?? 0) > 0 || (state.stage?.blurPx ?? 0) > 0.1;
  });
}

const zOf = (style: string): number => Number(/z-index:(-?\d+)/.exec(style)?.[1] ?? 0);

/** Un calque DOM glissé entre deux médias interdit de les fondre dans un seul canevas. */
export function overlaySplitsMedia(comp: ExtendedComposition, media: StageMedia[], nodes: StageNode[], timeUs: number): boolean {
  if (media.length < 2) return false;
  const depths = media.map((entry) => evaluateLayer({ comp, clipId: entry.clipId, trackId: entry.trackId, startUs: entry.startUs, timeUs }).zIndex);
  const [low, high] = [Math.min(...depths), Math.max(...depths)];
  return nodes.some((node) => node.kind !== 'decor' && zOf(node.style) > low && zOf(node.style) < high);
}

type Affine = [number, number, number, number, number, number];

const multiply = (m: Affine, n: Affine): Affine => [
  m[0] * n[0] + m[2] * n[1],
  m[1] * n[0] + m[3] * n[1],
  m[0] * n[2] + m[2] * n[3],
  m[1] * n[2] + m[3] * n[3],
  m[0] * n[4] + m[2] * n[5] + m[4],
  m[1] * n[4] + m[3] * n[5] + m[5],
];

const pose = (x: number, y: number, degrees: number, sx: number, sy: number): Affine => {
  const c = Math.cos((degrees * Math.PI) / 180);
  const s = Math.sin((degrees * Math.PI) / 180);
  return [c * sx, s * sx, -s * sy, c * sy, x, y];
};

/** Matrice boîte → scène, dans l’ordre CSS : translate · rotate · scale · transform autour de l’origine. */
function layerMatrix(state: LayerState, scale: { x: number; y: number }, width: number, height: number): Affine {
  const { transform: t, stage } = state;
  const ox = (width * (stage?.hasPuppet ? stage.originXPct : 50)) / 100;
  const oy = (height * (stage?.hasPuppet ? stage.originYPct : 50)) / 100;
  const outer = stage ? pose(stage.tx, stage.ty, stage.rotateDeg, stage.scaleX, stage.scaleY) : pose(0, 0, 0, 1, 1);
  const own = pose(t.posX, t.posY, t.rotationDeg, scale.x, scale.y);
  return multiply(multiply(multiply(pose(ox, oy, 0, 1, 1), outer), own), pose(-ox, -oy, 0, 1, 1));
}

/** Rectangle du média dans sa boîte, en fractions (`object-fit`). */
export function fittedRect(boxW: number, boxH: number, mediaW: number, mediaH: number, fit: 'contain' | 'cover'): [number, number, number, number] {
  if (mediaW <= 0 || mediaH <= 0) return [0, 0, 1, 1];
  const ratio = (fit === 'cover' ? Math.max : Math.min)(boxW / mediaW, boxH / mediaH);
  const w = (mediaW * ratio) / boxW;
  const h = (mediaH * ratio) / boxH;
  return [(1 - w) / 2, (1 - h) / 2, w, h];
}

export interface GpuSource {
  source: TexImageSource;
  width: number;
  height: number;
  /** Change dès que les pixels changent : évite les envois inutiles à la carte graphique. */
  version: string;
}

export interface GpuFrameOptions {
  sourceOf: (media: StageMedia) => GpuSource | null;
  adjust?: AdjustTransform;
  maskOverride?: { clipId: string; mask: CompositionClipMask } | null;
}

/** Couches du compositeur, du fond vers l’avant ; `null` tant qu’un média n’est pas décodé. */
export function buildGpuLayers(comp: ExtendedComposition, media: StageMedia[], timeUs: number, options: GpuFrameOptions): CompositorLayer[] | null {
  const transitions = activeTransitionsAt(comp, timeUs);
  const layers: CompositorLayer[] = [];
  for (const entry of media) {
    const pixels = options.sourceOf(entry);
    if (!pixels) return null;
    const state = evaluateLayer({
      comp,
      clipId: entry.clipId,
      trackId: entry.trackId,
      startUs: entry.startUs,
      timeUs,
      adjust: options.adjust,
      maskOverride: options.maskOverride,
    });
    const scale = mediaScale(comp, entry.clipId, Math.max(0, timeUs - entry.startUs), entry.durationUs, state.transform);
    const fit = fitModeForClip(comp, entry.clipId);
    const rect = fittedRect(comp.width, comp.height, pixels.width, pixels.height, fit);
    const tr = transitions.find((t) => t.fromClipId === entry.clipId || t.toClipId === entry.clipId);
    const transition: CompositorTransition | undefined = tr && {
      key: `${tr.fromClipId}>${tr.toClipId}`,
      role: tr.fromClipId === entry.clipId ? 'from' : 'to',
      kind: tr.kind,
      progress: tr.progress,
    };
    layers.push({
      id: entry.clipId,
      source: pixels.source,
      version: pixels.version,
      matrix: layerMatrix(state, scale, comp.width, comp.height),
      mediaRect: rect,
      vignetteRect: fit === 'cover' ? [0, 0, 1, 1] : rect,
      opacity: state.opacity,
      grade: evaluateEffectiveGradeAtTime(comp, entry.clipId, timeUs),
      mask: maskUniforms(state.mask, comp.width, comp.height),
      filter: state.filter,
      blurPx: state.stage?.blurPx ?? 0,
      zIndex: state.zIndex,
      blendMode: state.blendMode,
      transition,
    });
  }
  return layers.sort((a, b) => a.zIndex - b.zIndex);
}

function maskUniforms(mask: CompositionClipMask | undefined, width: number, height: number): CompositorLayer['mask'] {
  if (!mask) return null;
  const clampPct = (value: number, min: number) => Math.max(min, Math.min(100, value)) / 100;
  return {
    shape: mask.shape === 'ellipse' ? 3 : mask.shape === 'rounded_rect' ? 2 : 1,
    rect: [
      clampPct(finiteOr(mask.x_percent, 50), 0) * width,
      clampPct(finiteOr(mask.y_percent, 50), 0) * height,
      (clampPct(finiteOr(mask.width_percent, 80), 1) * width) / 2,
      (clampPct(finiteOr(mask.height_percent, 80), 1) * height) / 2,
    ],
    radius: Math.max(0, finiteOr(mask.corner_radius_px, 12)),
    feather: Math.max(0, finiteOr(mask.feather_px, 0)),
    invert: Boolean(mask.invert),
  };
}

/** Profondeur du canevas : celle du média le plus en avant. */
export function gpuCanvasZIndex(comp: ExtendedComposition, media: StageMedia[], timeUs: number): number {
  return Math.max(
    1,
    ...media.map((entry) => evaluateLayer({ comp, clipId: entry.clipId, trackId: entry.trackId, startUs: entry.startUs, timeUs }).zIndex),
  );
}
