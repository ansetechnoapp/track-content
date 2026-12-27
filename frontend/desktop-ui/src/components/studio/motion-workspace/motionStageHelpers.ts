import type {
  ClipStageMeta,
  Composition,
  StageActionKind,
  StageSemanticRole,
  StageUnifiedEasing,
} from '../../../lib/types';

export {
  DEFAULT_CHARACTER_RIG,
  evalUnifiedEasing,
  evaluateStageCameraAt,
  evaluateStageClipDelta,
  evaluateStagePuppetDelta,
} from '../../../lib/scene-engine/stageEval';
export {
  computeEffectiveStageZIndex,
  computeStageDofBlurPx,
  getMinCharacterZ,
  resolveFocusZ,
} from '../../../lib/scene-engine/layerStyles';

export interface StageActionCatalogItem {
  kind: StageActionKind;
  label: string;
  shortLabel: string;
  color: string;
  defaultDurationUs: number;
}

export const STAGE_ACTION_CATALOG: StageActionCatalogItem[] = [
  { kind: 'rise_in', label: 'Montée douce', shortLabel: 'Montée', color: '#22b8cf', defaultDurationUs: 800_000 },
  { kind: 'slide_left', label: 'Glisser depuis gauche', shortLabel: 'Glisser ←', color: '#5c7cfa', defaultDurationUs: 750_000 },
  { kind: 'slide_right', label: 'Glisser depuis droite', shortLabel: 'Glisser →', color: '#7950f2', defaultDurationUs: 750_000 },
  { kind: 'drop_in', label: 'Descente souple', shortLabel: 'Descente', color: '#20c997', defaultDurationUs: 750_000 },
  { kind: 'scale_pop', label: 'Apparition échelle', shortLabel: 'Apparition', color: '#fcc419', defaultDurationUs: 650_000 },
  { kind: 'zoom_push', label: 'Zoom subtil', shortLabel: 'Zoom', color: '#ff922b', defaultDurationUs: 2_000_000 },
  { kind: 'float_idle', label: 'Flottement organique', shortLabel: 'Flottement', color: '#e64980', defaultDurationUs: 2_500_000 },
  { kind: 'head_tilt', label: 'Inclinaison tête', shortLabel: 'Tête', color: '#12b886', defaultDurationUs: 1_800_000 },
  { kind: 'breathing', label: 'Respiration', shortLabel: 'Respiration', color: '#4dabf7', defaultDurationUs: 2_600_000 },
  { kind: 'subtle_nod', label: 'Hochement subtil', shortLabel: 'Hochement', color: '#9775fa', defaultDurationUs: 1_400_000 },
  { kind: 'lean_in', label: 'Avancée', shortLabel: 'Avancée', color: '#ffa94d', defaultDurationUs: 1_200_000 },
];

export const STAGE_PUPPET_ACTION_KINDS: StageActionKind[] = ['head_tilt', 'breathing', 'subtle_nod', 'lean_in'];

export const STAGE_EASING_OPTIONS: Array<{ id: StageUnifiedEasing; label: string }> = [
  { id: 'smooth', label: 'Smooth' },
  { id: 'snappy', label: 'Snappy' },
  { id: 'expo_out', label: 'Expo Out' },
  { id: 'linear', label: 'Linear' },
  { id: 'overshoot', label: 'Overshoot' },
];

export const STAGE_ROLE_LABELS: Record<StageSemanticRole, string> = {
  character: 'Personnage',
  prop: 'Objet',
  background: 'Décor',
  title: 'Titre',
};

export function detectFloatingGroundWarning(
  meta: ClipStageMeta | undefined,
  positionY: number,
): boolean {
  if (!meta) return false;
  if (meta.role !== 'character' && meta.role !== 'prop') return false;
  return positionY < -12 || meta.ground_offset_y < -5;
}

export function resolveStageClipLabel(comp: Composition | null | undefined, clipId: string): string {
  if (!comp) return `Calque ${clipId.slice(-5)}`;
  const assetName = (assetId: string) => comp.assets?.find((a) => a.asset_id === assetId)?.name;
  const v = comp.video_clips.find((c) => c.clip_id === clipId);
  if (v) return assetName(v.asset_id) || `Vidéo ${clipId.slice(-5)}`;
  const img = comp.image_clips.find((c) => c.clip_id === clipId);
  if (img) return assetName(img.asset_id) || `Image ${clipId.slice(-5)}`;
  const g = comp.graphic_clips.find((c) => c.clip_id === clipId);
  if (g) return g.label || `Graphique ${clipId.slice(-5)}`;
  const t = comp.text_clips.find((c) => c.clip_id === clipId);
  if (t) return t.text?.trim().slice(0, 28) || `Texte ${clipId.slice(-5)}`;
  const q = comp.quiz_clips.find((c) => c.clip_id === clipId);
  if (q) return q.draft?.question?.trim().slice(0, 28) || `Quiz ${clipId.slice(-5)}`;
  return `Calque ${clipId.slice(-5)}`;
}
