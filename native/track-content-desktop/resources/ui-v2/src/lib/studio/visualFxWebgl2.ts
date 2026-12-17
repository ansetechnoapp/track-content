import type { ExtendedComposition } from '../studio.svelte';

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

export const VISUAL_FX_WEBGL2_FRAGMENT_SHADER = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;

uniform sampler2D u_tex;
uniform float u_exposure;
uniform float u_contrast;
uniform float u_saturation;
uniform float u_temperature;
uniform float u_highlights;
uniform float u_shadows;
uniform float u_vignette;
uniform float u_fade;
uniform float u_intensity;
uniform int u_transitionKind;
uniform float u_progress;

void main() {
  vec4 texel = texture(u_tex, v_uv);
  vec3 col = texel.rgb;

  col *= pow(2.0, u_exposure);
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

  float dist = distance(v_uv, vec2(0.5));
  float vig = smoothstep(0.35, 0.85, dist) * clamp(u_vignette, 0.0, 1.0);
  col *= (1.0 - vig * 0.65);

  vec3 graded = mix(texel.rgb, clamp(col, 0.0, 1.0), clamp(u_intensity, 0.0, 1.0));
  float alpha = texel.a;
  if (u_transitionKind == 1) {
    alpha *= clamp(u_progress, 0.0, 1.0);
  }
  outColor = vec4(graded, alpha);
}
`;

const VERTEX_SHADER = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = a_pos * 0.5 + 0.5;
  gl_Position = vec4(a_pos, 0.0, 1.0);
}
`;

export function isWebgl2Available(): boolean {
  if (typeof document === 'undefined') return false;
  try {
    const canvas = document.createElement('canvas');
    return Boolean(canvas.getContext('webgl2'));
  } catch {
    return false;
  }
}

export class VisualFxWebgl2Renderer {
  private gl: WebGL2RenderingContext | null = null;
  private program: WebGLProgram | null = null;
  private texture: WebGLTexture | null = null;
  private vao: WebGLVertexArrayObject | null = null;
  private contextLost = false;

  constructor(private readonly canvas: HTMLCanvasElement) {
    this.canvas.addEventListener('webglcontextlost', this.onContextLost);
    this.init();
  }

  private onContextLost = (e: Event) => {
    e.preventDefault();
    this.contextLost = true;
    this.program = null;
  };

  private init(): void {
    const gl = this.canvas.getContext('webgl2');
    if (!gl) return;
    this.gl = gl;

    const vs = this.compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER);
    const fs = this.compileShader(gl, gl.FRAGMENT_SHADER, VISUAL_FX_WEBGL2_FRAGMENT_SHADER);
    if (!vs || !fs) return;

    const prog = gl.createProgram();
    if (!prog) return;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      gl.deleteProgram(prog);
      return;
    }
    this.program = prog;

    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, 'a_pos');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    this.vao = vao;
    this.texture = gl.createTexture();
  }

  private compileShader(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader | null {
    const shader = gl.createShader(type);
    if (!shader) return null;
    gl.shaderSource(shader, src);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      gl.deleteShader(shader);
      return null;
    }
    return shader;
  }

  renderFrame(
    source: TexImageSource,
    grade: ColorGradeSpec | null,
    transition?: { kindIndex: number; progress: number } | null
  ): boolean {
    if (this.contextLost || !this.gl || !this.program || !this.texture || !this.vao) {
      return false;
    }
    const gl = this.gl;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.useProgram(this.program);
    gl.bindVertexArray(this.vao);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);

    const g = grade ?? {};
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_exposure'), g.exposure ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_contrast'), g.contrast ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_saturation'), g.saturation ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_temperature'), g.temperature ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_highlights'), g.highlights ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_shadows'), g.shadows ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_vignette'), g.vignette ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_fade'), g.fade ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_intensity'), g.intensity ?? 1);
    gl.uniform1i(gl.getUniformLocation(this.program, 'u_transitionKind'), transition?.kindIndex ?? 0);
    gl.uniform1f(gl.getUniformLocation(this.program, 'u_progress'), transition?.progress ?? 1);

    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    return true;
  }

  dispose(): void {
    this.canvas.removeEventListener('webglcontextlost', this.onContextLost);
    if (!this.gl) return;
    if (this.program) this.gl.deleteProgram(this.program);
    if (this.texture) this.gl.deleteTexture(this.texture);
    if (this.vao) this.gl.deleteVertexArray(this.vao);
    this.program = null;
    this.texture = null;
    this.vao = null;
    this.gl = null;
  }
}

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

  return acc;
}

export function evaluateTransitionVisualAtTime(
  comp: ExtendedComposition | null,
  clipId: string,
  timeUs: number
): TransitionVisualState | null {
  if (!comp) return null;
  const rawComp = comp as unknown as Record<string, unknown>;
  const transitions = (rawComp.clip_transitions ?? rawComp.clipTransitions ?? []) as Array<{
    from_clip_id?: string;
    to_clip_id?: string;
    kind?: string;
    duration_us?: number;
  }>;

  for (const tr of transitions) {
    if (tr.from_clip_id !== clipId && tr.to_clip_id !== clipId) continue;
    const allClips = [...(comp.video_clips ?? []), ...(comp.image_clips ?? [])];
    const fromClip = allClips.find((c) => c.clip_id === tr.from_clip_id);
    const toClip = allClips.find((c) => c.clip_id === tr.to_clip_id);
    if (!fromClip || !toClip) continue;

    const cutUs = fromClip.start_us + fromClip.duration_us;
    const dur = Math.max(200_000, tr.duration_us ?? 500_000);
    const half = dur / 2;
    if (timeUs < cutUs - half || timeUs > cutUs + half) continue;

    const p = Math.max(0, Math.min(1, (timeUs - (cutUs - half)) / dur));
    const isIncoming = tr.to_clip_id === clipId;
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
        state.opacityMul = isIncoming ? p : 1 - p;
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
      case 'zoom_in':
        state.scaleMul = isIncoming ? 0.85 + 0.15 * p : 1 + 0.2 * p;
        state.opacityMul = isIncoming ? p : 1 - p;
        break;
      case 'blur_dissolve':
        state.blurPx = (1 - Math.abs(p * 2 - 1)) * 12;
        state.opacityMul = isIncoming ? p : 1 - p;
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
