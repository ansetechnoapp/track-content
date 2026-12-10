import type {
  StageLight,
  StageLightBlendMode,
  StageLightPreset,
  StageTextureKind,
  StageWorldConfig,
} from '../../../lib/types';
import { evalUnifiedEasing } from './motionStageHelpers';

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

export function evaluateStageLightAt(
  light: StageLight,
  frame: number,
): [number, number, number, number] {
  const keys = [...(light.keyframes ?? [])].sort((a, b) => a.frame - b.frame);
  if (keys.length === 0) {
    return [50, 35, light.intensity, light.radius_percent];
  }
  const first = keys[0];
  if (frame <= first.frame) {
    return [
      first.x_percent,
      first.y_percent,
      first.intensity ?? light.intensity,
      first.radius_percent ?? light.radius_percent,
    ];
  }
  const last = keys[keys.length - 1];
  if (frame >= last.frame) {
    return [
      last.x_percent,
      last.y_percent,
      last.intensity ?? light.intensity,
      last.radius_percent ?? light.radius_percent,
    ];
  }
  for (let i = 0; i < keys.length - 1; i++) {
    const a = keys[i];
    const b = keys[i + 1];
    if (frame >= a.frame && frame <= b.frame) {
      if (b.frame === a.frame) {
        return [
          b.x_percent,
          b.y_percent,
          b.intensity ?? light.intensity,
          b.radius_percent ?? light.radius_percent,
        ];
      }
      const t = evalUnifiedEasing(light.unified_easing, (frame - a.frame) / (b.frame - a.frame));
      const lerp = (u: number, v: number) => u + (v - u) * t;
      return [
        lerp(a.x_percent, b.x_percent),
        lerp(a.y_percent, b.y_percent),
        lerp(a.intensity ?? light.intensity, b.intensity ?? light.intensity),
        lerp(a.radius_percent ?? light.radius_percent, b.radius_percent ?? light.radius_percent),
      ];
    }
  }
  return [50, 35, light.intensity, light.radius_percent];
}

export function buildWorldBackgroundCss(world: StageWorldConfig): string {
  const g = world.gradient_hex || world.background_hex;
  return `linear-gradient(135deg, ${world.background_hex} 0%, ${g} 100%)`;
}

export function buildWorldGradeFilterCss(world: StageWorldConfig): string {
  const parts: string[] = [];
  if (Math.abs(world.contrast) > 0.005) {
    parts.push(`contrast(${(1 + world.contrast).toFixed(2)})`);
  }
  if (Math.abs(world.saturation) > 0.005) {
    parts.push(`saturate(${Math.max(0, 1 + world.saturation).toFixed(2)})`);
  }
  if (world.warmth > 0.005) {
    parts.push(`sepia(${(world.warmth * 0.45).toFixed(2)})`);
  }
  return parts.length > 0 ? parts.join(' ') : 'none';
}

export function buildWorldTextureDataUri(kind: StageTextureKind): string | null {
  let svg = '';
  switch (kind) {
    case 'subtle_grid':
      svg = `<svg xmlns='http://www.w3.org/2000/svg' width='32' height='32'><path d='M32 0H0v32' fill='none' stroke='rgba(255,255,255,0.22)' stroke-width='1'/></svg>`;
      break;
    case 'halftone':
      svg = `<svg xmlns='http://www.w3.org/2000/svg' width='12' height='12'><circle cx='3' cy='3' r='1.4' fill='rgba(0,0,0,0.28)'/><circle cx='9' cy='9' r='1.4' fill='rgba(0,0,0,0.28)'/></svg>`;
      break;
    case 'scanlines':
      svg = `<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='2' fill='rgba(0,0,0,0.35)'/></svg>`;
      break;
    case 'paper_grain':
    case 'film_grain':
      svg = `<svg xmlns='http://www.w3.org/2000/svg' width='64' height='64'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.85' numOctaves='2' stitchTiles='stitch'/></filter><rect width='64' height='64' filter='url(#n)' opacity='0.45'/></svg>`;
      break;
    case 'none':
    default:
      return null;
  }
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}

export function lightBlendToCss(mode: StageLightBlendMode): string {
  switch (mode) {
    case 'overlay':
      return 'overlay';
    case 'soft_light':
      return 'soft-light';
    case 'add':
      return 'plus-lighter';
    case 'screen':
    default:
      return 'screen';
  }
}
