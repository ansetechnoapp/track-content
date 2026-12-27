import type { ExtendedComposition } from './studioTypes';

export interface ColorGradeSpec {
  lut_preset?: string | null;
  exposure?: number;
  contrast?: number;
  saturation?: number;
  temperature?: number;
  highlights?: number;
  shadows?: number;
  vignette?: number;
  fade?: number;
  intensity?: number;
}

export interface TransitionVisualState {
  opacityMul: number;
  translateXPct: number;
  scaleMul: number;
  blurPx: number;
  clipPath: string;
  dipColor: string | null;
  dipOpacity: number;
}

/**
 * Passe « calque » : cadrage, étalonnage et masque d’un média vers une texture prémultipliée.
 * L’équation d’étalonnage est reproduite telle quelle par `span_compiler.rs::apply_grade`.
 */
export const VISUAL_FX_WEBGL2_FRAGMENT_SHADER = `#version 300 es
precision highp float;
in vec2 v_box;
out vec4 outColor;

uniform sampler2D u_tex;
uniform vec4 u_mediaRect;
uniform vec4 u_vignetteRect;
uniform vec2 u_boxPx;
uniform float u_opacity;
uniform float u_exposure;
uniform float u_contrast;
uniform float u_saturation;
uniform float u_temperature;
uniform float u_highlights;
uniform float u_shadows;
uniform float u_vignette;
uniform float u_fade;
uniform float u_intensity;
uniform int u_maskShape;
uniform vec4 u_maskRect;
uniform float u_maskRadius;
uniform float u_maskFeather;
uniform bool u_maskInvert;

vec3 grade(vec3 source, vec2 uv) {
  vec3 col = source * pow(2.0, u_exposure);
  col = (col - 0.5) * (1.0 + u_contrast) + 0.5;
  col.r += u_temperature * 0.08;
  col.b -= u_temperature * 0.08;

  float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
  col = mix(vec3(luma), col, 1.0 + u_saturation);

  float hiMask = smoothstep(0.55, 1.0, luma);
  float shMask = 1.0 - smoothstep(0.0, 0.45, luma);
  col += hiMask * u_highlights * 0.15;
  col += shMask * u_shadows * 0.15;

  col = mix(col, vec3(0.12) + col * 0.85, clamp(u_fade, 0.0, 1.0));
  col = clamp(col, 0.0, 1.0);

  float vig = smoothstep(0.35, 0.85, distance(uv, vec2(0.5))) * clamp(u_vignette, 0.0, 1.0);
  col *= (1.0 - vig * 0.65);
  return mix(source, col, clamp(u_intensity, 0.0, 1.0));
}

float maskAlpha(vec2 p) {
  if (u_maskShape == 0) return 1.0;
  vec2 q = p - u_maskRect.xy;
  float d;
  if (u_maskShape == 3) {
    d = (length(q / max(u_maskRect.zw, vec2(0.5))) - 1.0) * min(u_maskRect.z, u_maskRect.w);
  } else {
    float r = u_maskShape == 2 ? min(u_maskRadius, min(u_maskRect.z, u_maskRect.w)) : 0.0;
    vec2 e = abs(q) - u_maskRect.zw + r;
    d = length(max(e, 0.0)) + min(max(e.x, e.y), 0.0) - r;
  }
  float edge = max(0.5, u_maskFeather);
  float a = 1.0 - smoothstep(-edge, edge, d);
  return u_maskInvert ? 1.0 - a : a;
}

void main() {
  vec2 uv = (v_box - u_mediaRect.xy) / u_mediaRect.zw;
  if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
    outColor = vec4(0.0);
    return;
  }
  vec4 texel = texture(u_tex, uv);
  vec3 col = texel.a > 0.0 ? texel.rgb / texel.a : vec3(0.0);
  col = grade(col, (v_box - u_vignetteRect.xy) / u_vignetteRect.zw);
  float alpha = texel.a * u_opacity * maskAlpha(v_box * u_boxPx);
  outColor = vec4(col * alpha, alpha);
}
`;

/** Transitions à deux textures : le plan sortant et le plan entrant, tous deux plein cadre. */
export const TRANSITION_KINDS = [
  'cross_dissolve',
  'dip_to_black',
  'dip_to_white',
  'slide_left',
  'slide_right',
  'wipe_left',
  'wipe_right',
  'zoom_in',
  'blur_dissolve',
] as const;

export const TRANSITION_FRAGMENT_SHADER = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;
uniform sampler2D u_texA;
uniform sampler2D u_texB;
uniform int u_transitionKind;
uniform float u_progress;

vec4 at(sampler2D tex, vec2 uv) {
  bool inside = all(greaterThanEqual(uv, vec2(0.0))) && all(lessThanEqual(uv, vec2(1.0)));
  return inside ? texture(tex, uv) : vec4(0.0);
}

void main() {
  float p = clamp(u_progress, 0.0, 1.0);
  if (u_transitionKind == 1 || u_transitionKind == 2) {
    vec4 dip = vec4(vec3(u_transitionKind == 2 ? 1.0 : 0.0), 1.0);
    outColor = p < 0.5 ? mix(at(u_texA, v_uv), dip, p * 2.0) : mix(dip, at(u_texB, v_uv), p * 2.0 - 1.0);
  } else if (u_transitionKind == 3) {
    float x = v_uv.x + p;
    outColor = x < 1.0 ? at(u_texA, vec2(x, v_uv.y)) : at(u_texB, vec2(x - 1.0, v_uv.y));
  } else if (u_transitionKind == 4) {
    float x = v_uv.x - p;
    outColor = x >= 0.0 ? at(u_texA, vec2(x, v_uv.y)) : at(u_texB, vec2(x + 1.0, v_uv.y));
  } else if (u_transitionKind == 5) {
    outColor = v_uv.x >= 1.0 - p ? at(u_texB, v_uv) : at(u_texA, v_uv);
  } else if (u_transitionKind == 6) {
    outColor = v_uv.x < p ? at(u_texB, v_uv) : at(u_texA, v_uv);
  } else if (u_transitionKind == 7) {
    vec4 a = at(u_texA, (v_uv - 0.5) / (1.0 + 0.2 * p) + 0.5);
    vec4 b = at(u_texB, (v_uv - 0.5) / (0.85 + 0.15 * p) + 0.5);
    outColor = mix(a, b, p);
  } else {
    outColor = mix(at(u_texA, v_uv), at(u_texB, v_uv), p);
  }
}
`;

export function evaluateEffectiveGradeAtTime(
  comp: ExtendedComposition | null,
  clipId: string,
  timeUs: number
): ColorGradeSpec | null {
  if (!comp) return null;
  const rawComp = comp as unknown as Record<string, unknown>;
  const grades = (rawComp.clip_color_grades ?? rawComp.clipColorGrades ?? {}) as Record<
    string,
    ColorGradeSpec
  >;
  const base = grades[clipId] ?? null;
  const layers = ((rawComp.adjustment_layers ?? rawComp.adjustmentLayers ?? []) as Array<{
    enabled?: boolean;
    start_us?: number;
    duration_us?: number;
    grade?: ColorGradeSpec;
  }>).filter(
    (l) =>
      l &&
      l.enabled !== false &&
      timeUs >= (l.start_us ?? 0) &&
      timeUs < (l.start_us ?? 0) + (l.duration_us ?? 0)
  );

  if (!base && layers.length === 0) return null;

  const acc: Required<Omit<ColorGradeSpec, 'lut_preset'>> & { lut_preset: string | null } = {
    lut_preset: base?.lut_preset ?? null,
    exposure: 0,
    contrast: 0,
    saturation: 0,
    temperature: 0,
    highlights: 0,
    shadows: 0,
    vignette: 0,
    fade: 0,
    intensity: 1,
  };

  if (base) {
    const k = Math.max(0, Math.min(1, base.intensity ?? 1));
    acc.exposure += (base.exposure ?? 0) * k;
    acc.contrast += (base.contrast ?? 0) * k;
    acc.saturation += (base.saturation ?? 0) * k;
    acc.temperature += (base.temperature ?? 0) * k;
    acc.highlights += (base.highlights ?? 0) * k;
    acc.shadows += (base.shadows ?? 0) * k;
    acc.vignette = (base.vignette ?? 0) * k;
    acc.fade = (base.fade ?? 0) * k;
  }

  for (const layer of layers) {
    const g = layer.grade ?? {};
    const k = Math.max(0, Math.min(1, g.intensity ?? 1));
    acc.exposure += (g.exposure ?? 0) * k;
    acc.contrast += (g.contrast ?? 0) * k;
    acc.saturation += (g.saturation ?? 0) * k;
    acc.temperature += (g.temperature ?? 0) * k;
    acc.highlights += (g.highlights ?? 0) * k;
    acc.shadows += (g.shadows ?? 0) * k;
    acc.vignette = Math.max(acc.vignette, (g.vignette ?? 0) * k);
    acc.fade = Math.max(acc.fade, (g.fade ?? 0) * k);
    if (!acc.lut_preset && g.lut_preset) acc.lut_preset = g.lut_preset;
  }

  // Mêmes bornes que `ColorGradeSpec::sanitized` : la LUT de l’export doit rester identique.
  for (const key of ['exposure', 'contrast', 'saturation', 'temperature', 'highlights', 'shadows'] as const) {
    acc[key] = Math.max(-1, Math.min(1, acc[key]));
  }
  acc.vignette = Math.max(0, Math.min(1, acc.vignette));
  acc.fade = Math.max(0, Math.min(1, acc.fade));
  return acc;
}

export interface ActiveTransition {
  fromClipId: string;
  toClipId: string;
  kind: string;
  progress: number;
}

interface TransitionEntry {
  from_clip_id: string;
  to_clip_id: string;
  kind: string;
  duration_us?: number;
}

export function clipTransitions(comp: ExtendedComposition): TransitionEntry[] {
  return (comp as ExtendedComposition & { clip_transitions?: TransitionEntry[] }).clip_transitions ?? [];
}

/** Transitions en cours à `timeUs` : la fenêtre est centrée sur la coupe. */
export function activeTransitionsAt(comp: ExtendedComposition, timeUs: number): ActiveTransition[] {
  const clips = [...comp.video_clips, ...comp.image_clips];
  const active: ActiveTransition[] = [];
  for (const tr of clipTransitions(comp)) {
    const from = clips.find((clip) => clip.clip_id === tr.from_clip_id);
    const to = clips.find((clip) => clip.clip_id === tr.to_clip_id);
    if (!from || !to) continue;
    const duration = Math.max(200_000, tr.duration_us ?? 500_000);
    const start = from.start_us + from.duration_us - duration / 2;
    if (timeUs < start || timeUs >= start + duration) continue;
    active.push({
      fromClipId: tr.from_clip_id,
      toClipId: tr.to_clip_id,
      kind: tr.kind,
      progress: Math.max(0, Math.min(1, (timeUs - start) / duration)),
    });
  }
  return active;
}

/** Équivalent CSS d’une transition, utilisé seulement quand WebGL 2 est indisponible. */
export function evaluateTransitionVisualAtTime(
  comp: ExtendedComposition | null,
  clipId: string,
  timeUs: number
): TransitionVisualState | null {
  if (!comp) return null;
  for (const tr of activeTransitionsAt(comp, timeUs)) {
    if (tr.fromClipId !== clipId && tr.toClipId !== clipId) continue;
    const p = tr.progress;
    const isIncoming = tr.toClipId === clipId;
    const state: TransitionVisualState = {
      opacityMul: 1,
      translateXPct: 0,
      scaleMul: 1,
      blurPx: 0,
      clipPath: 'none',
      dipColor: null,
      dipOpacity: 0,
    };

    switch (tr.kind) {
      case 'cross_dissolve':
        // Le plan entrant est posé au-dessus : lui seul change d’opacité.
        state.opacityMul = isIncoming ? p : 1;
        break;
      case 'dip_to_black':
        state.dipColor = '#000000';
        state.dipOpacity = 1 - Math.abs(p * 2 - 1);
        state.opacityMul = isIncoming ? (p >= 0.5 ? 1 : 0) : p < 0.5 ? 1 : 0;
        break;
      case 'dip_to_white':
        state.dipColor = '#ffffff';
        state.dipOpacity = 1 - Math.abs(p * 2 - 1);
        state.opacityMul = isIncoming ? (p >= 0.5 ? 1 : 0) : p < 0.5 ? 1 : 0;
        break;
      case 'slide_left':
        state.translateXPct = isIncoming ? (1 - p) * 100 : -p * 100;
        break;
      case 'slide_right':
        state.translateXPct = isIncoming ? -(1 - p) * 100 : p * 100;
        break;
      case 'wipe_left':
        state.clipPath = isIncoming ? `inset(0 0 0 ${(1 - p) * 100}%)` : 'none';
        break;
      case 'wipe_right':
        state.clipPath = isIncoming ? `inset(0 ${(1 - p) * 100}% 0 0)` : 'none';
        break;
      case 'zoom_in':
        state.scaleMul = isIncoming ? 0.85 + 0.15 * p : 1 + 0.2 * p;
        state.opacityMul = isIncoming ? p : 1;
        break;
      case 'blur_dissolve':
        state.blurPx = (1 - Math.abs(p * 2 - 1)) * 12;
        state.opacityMul = isIncoming ? p : 1;
        break;
    }
    return state;
  }
  return null;
}

export function gradeSpecToCssFilter(grade: ColorGradeSpec | null): {
  filter: string;
  vignetteIntensity: number;
} {
  if (!grade) return { filter: '', vignetteIntensity: 0 };
  const k = Math.max(0, Math.min(1, grade.intensity ?? 1));
  const parts: string[] = [];
  const brightness = 1 + (grade.exposure ?? 0) * 0.45 * k;
  const contrast = 1 + (grade.contrast ?? 0) * 0.5 * k;
  const saturate = Math.max(0, 1 + (grade.saturation ?? 0) * k);
  const sepia = Math.max(0, (grade.temperature ?? 0) * 0.28 * k);
  const hue = (grade.temperature ?? 0) < 0 ? (grade.temperature ?? 0) * 18 * k : 0;

  if (Math.abs(brightness - 1) > 0.01) parts.push(`brightness(${brightness.toFixed(3)})`);
  if (Math.abs(contrast - 1) > 0.01) parts.push(`contrast(${contrast.toFixed(3)})`);
  if (Math.abs(saturate - 1) > 0.01) parts.push(`saturate(${saturate.toFixed(3)})`);
  if (sepia > 0.01) parts.push(`sepia(${sepia.toFixed(3)})`);
  if (Math.abs(hue) > 0.2) parts.push(`hue-rotate(${hue.toFixed(1)}deg)`);

  return {
    filter: parts.join(' '),
    vignetteIntensity: Math.max(0, Math.min(1, (grade.vignette ?? 0) * k)),
  };
}
