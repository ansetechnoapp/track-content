import type { StageLightBlendMode, StageLightPreset } from '../../../lib/types';

export {
  buildWorldBackgroundCss,
  buildWorldGradeFilterCss,
  buildWorldTextureDataUri,
  evaluateStageLightAt,
  lightBlendToCss,
} from '../../../lib/scene-engine/stageWorld';

export interface StageLightPresetDef {
  id: StageLightPreset;
  label: string;
  color_hex: string;
  intensity: number;
  radius_percent: number;
  softness: number;
  blend_mode: StageLightBlendMode;
}

export const STAGE_LIGHT_PRESETS: StageLightPresetDef[] = [
  {
    id: 'warm_key',
    label: 'Chaude ciné',
    color_hex: '#ffcf87',
    intensity: 0.58,
    radius_percent: 48,
    softness: 0.72,
    blend_mode: 'screen',
  },
  {
    id: 'cool_rim',
    label: 'Contre-jour',
    color_hex: '#38bdf8',
    intensity: 0.52,
    radius_percent: 44,
    softness: 0.68,
    blend_mode: 'screen',
  },
  {
    id: 'dramatic_spot',
    label: 'Spot dramatique',
    color_hex: '#dbeafe',
    intensity: 0.72,
    radius_percent: 36,
    softness: 0.55,
    blend_mode: 'screen',
  },
  {
    id: 'ambient_paper',
    label: 'Papier doux',
    color_hex: '#fef3c7',
    intensity: 0.42,
    radius_percent: 68,
    softness: 0.85,
    blend_mode: 'soft_light',
  },
  {
    id: 'neon_accent',
    label: 'Néon',
    color_hex: '#f472b6',
    intensity: 0.65,
    radius_percent: 42,
    softness: 0.62,
    blend_mode: 'add',
  },
];
