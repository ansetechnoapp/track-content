import type { LiveSceneLayerInfo } from '../../../lib/studio/motionCraftModel';
import type { ClipCanvasBox } from './previewTransformHelpers';

export interface LiveScenePickContext {
  clipId: string;
  zIndex: number;
  localTimeSec: number;
  sceneWidth: number;
  sceneHeight: number;
  layers: LiveSceneLayerInfo[];
}

export interface PickTarget {
  key: string;
  clipId: string;
  subElementId: string | null;
  kind: ClipCanvasBox['kind'] | 'live_scene' | 'scene_element';
  label: string;
}

export function boxContainsPoint(box: ClipCanvasBox, x: number, y: number): boolean {
  const rad = (-box.rotationDeg * Math.PI) / 180;
  const dx = x - box.centerX;
  const dy = y - box.centerY;
  const lx = dx * Math.cos(rad) - dy * Math.sin(rad);
  const ly = dx * Math.sin(rad) + dy * Math.cos(rad);
  return Math.abs(lx) <= box.width / 2 && Math.abs(ly) <= box.height / 2;
}

/** Tout ce qui se trouve sous un point, du premier plan vers l'arrière-plan. */
export function buildPickStack(opts: {
  boxes: ClipCanvasBox[];
  live: LiveScenePickContext | null;
  xComp: number;
  yComp: number;
  compWidth: number;
  compHeight: number;
  labelFor: (clipId: string) => string;
}): PickTarget[] {
  const { boxes, live, xComp, yComp } = opts;
  const natives = [...boxes].reverse().filter((b) => b.clipId !== live?.clipId && boxContainsPoint(b, xComp, yComp));
  const toTarget = (b: ClipCanvasBox): PickTarget => ({
    key: b.clipId,
    clipId: b.clipId,
    subElementId: null,
    kind: b.kind,
    label: opts.labelFor(b.clipId),
  });
  if (!live) return natives.map(toTarget);

  const sx = (xComp / Math.max(1, opts.compWidth)) * live.sceneWidth;
  const sy = (yComp / Math.max(1, opts.compHeight)) * live.sceneHeight;
  const elements = live.layers
    .filter(
      (l) =>
        !l.hidden &&
        live.localTimeSec >= l.startSec &&
        live.localTimeSec <= l.startSec + l.durationSec &&
        sx >= l.rect.x &&
        sx <= l.rect.x + l.rect.w &&
        sy >= l.rect.y &&
        sy <= l.rect.y + l.rect.h,
    )
    .sort((a, b) => Number(b.override.zIndex ?? 0) - Number(a.override.zIndex ?? 0) || b.order - a.order)
    .map<PickTarget>((l) => ({
      key: `${live.clipId}#${l.id}`,
      clipId: live.clipId,
      subElementId: l.id,
      kind: 'scene_element',
      label: l.label,
    }));
  const scene: PickTarget[] =
    elements.length > 0
      ? elements
      : [{ key: live.clipId, clipId: live.clipId, subElementId: null, kind: 'live_scene', label: opts.labelFor(live.clipId) }];
  return [
    ...natives.filter((b) => b.zIndex > live.zIndex).map(toTarget),
    ...scene,
    ...natives.filter((b) => b.zIndex <= live.zIndex).map(toTarget),
  ];
}
