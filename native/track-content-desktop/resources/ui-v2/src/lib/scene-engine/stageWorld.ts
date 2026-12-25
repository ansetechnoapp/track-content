/** Décor et lumières de scène (`StageWorld`, `StageLights`), communs à l’aperçu et à l’export. */
import type {
  Composition,
  StageLight,
  StageLightBlendMode,
  StageTextureKind,
  StageWorldConfig,
} from '../types';
import { evalUnifiedEasing } from './stageEval';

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

const FILL = 'position:absolute;inset:0;pointer-events:none;';

export function stageFrameIndex(comp: Pick<Composition, 'fps_num' | 'fps_den'>, timeUs: number): number {
  const fps = (comp.fps_num || 30) / Math.max(1, comp.fps_den || 1);
  return Math.max(0, Math.round((timeUs / 1_000_000) * fps));
}

export function stageBackdropMarkup(world: StageWorldConfig | null | undefined): { style: string; html: string } | null {
  if (!world) return null;
  const texture = buildWorldTextureDataUri(world.texture_kind);
  const opacity = Math.max(0, Math.min(1, 1 - (world.blend_with_original ?? 0)));
  return {
    style: `${FILL}z-index:0;background:${buildWorldBackgroundCss(world)};opacity:${opacity};filter:${buildWorldGradeFilterCss(world)};`,
    html:
      texture && world.texture_opacity > 0
        ? `<div style='${FILL}background-image:${texture.replaceAll("'", '&#39;')};opacity:${world.texture_opacity};'></div>`
        : '',
  };
}

export type StageLightPose = [number, number, number, number];

export function stageLightHaloStyle(light: StageLight, [x, y, intensity, radius]: StageLightPose): string {
  const falloff = Math.round((1 - light.softness * 0.5) * 70);
  return `position:absolute;left:${x}%;top:${y}%;width:${radius * 2}%;height:${radius * 2}%;transform:translate(-50%,-50%);border-radius:999px;pointer-events:none;opacity:${Math.max(0, Math.min(1, intensity))};mix-blend-mode:${lightBlendToCss(light.blend_mode)};background:radial-gradient(circle, ${light.color_hex} 0%, ${light.color_hex}55 ${falloff}%, transparent 72%);`;
}

/** Halos, grain et vignettage du décor : un seul balisage pour les deux surfaces. */
export function stageLightsMarkup(
  comp: Pick<Composition, 'fps_num' | 'fps_den' | 'stage_world' | 'stage_lights'>,
  timeUs: number,
  poseOf?: (light: StageLight, frame: number) => StageLightPose,
): { style: string; html: string } | null {
  const world = comp.stage_world ?? null;
  const lights = (comp.stage_lights ?? []).filter((light) => light.enabled !== false);
  if (lights.length === 0 && !(world && (world.vignette > 0 || world.grain > 0))) return null;
  const frame = stageFrameIndex(comp, timeUs);
  const parts = lights.map(
    (light) => `<div style="${stageLightHaloStyle(light, poseOf?.(light, frame) ?? evaluateStageLightAt(light, frame))}"></div>`,
  );
  if (world && world.grain > 0) {
    const grain = (buildWorldTextureDataUri('film_grain') ?? 'none').replaceAll("'", '&#39;');
    parts.push(`<div style='${FILL}background-image:${grain};opacity:${Math.min(1, world.grain)};mix-blend-mode:overlay;'></div>`);
  }
  if (world && world.vignette > 0) {
    const edge = Math.min(0.85, world.vignette * 0.75).toFixed(2);
    parts.push(`<div style="${FILL}background:radial-gradient(circle, rgba(0,0,0,0) 45%, rgba(0,0,0,${edge}) 100%);"></div>`);
  }
  return { style: `${FILL}z-index:8800;`, html: parts.join('') };
}

/** Lumières et grain se mélangent au plan : un overlay transparent ne suffit plus. */
export function stageWorldNeedsBackdrop(comp: Pick<Composition, 'stage_world' | 'stage_lights'>): boolean {
  return (comp.stage_lights ?? []).some((light) => light.enabled !== false) || (comp.stage_world?.grain ?? 0) > 0;
}
