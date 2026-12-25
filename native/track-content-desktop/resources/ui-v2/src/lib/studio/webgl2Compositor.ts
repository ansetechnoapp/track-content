/**
 * Compositeur WebGL 2 de la scène, partagé par l’aperçu et la page d’export.
 *
 * Il ne choisit rien : `scene-engine/gpuFrame.ts` lui donne des matrices, des rectangles et des
 * réglages déjà évalués. Tout est calculé en alpha prémultiplié, à la taille de la composition.
 */
import {
  TRANSITION_FRAGMENT_SHADER,
  TRANSITION_KINDS,
  VISUAL_FX_WEBGL2_FRAGMENT_SHADER,
  type ColorGradeSpec,
} from './visualFxWebgl2';

export interface CompositorTransition {
  key: string;
  role: 'from' | 'to';
  kind: string;
  progress: number;
}

export interface CompositorLayer {
  id: string;
  source: TexImageSource;
  version: string;
  /** Matrice affine boîte (px) → scène (px). */
  matrix: [number, number, number, number, number, number];
  /** Rectangle du média dans sa boîte, en fractions. */
  mediaRect: [number, number, number, number];
  vignetteRect: [number, number, number, number];
  opacity: number;
  grade: ColorGradeSpec | null;
  mask: { shape: number; rect: [number, number, number, number]; radius: number; feather: number; invert: boolean } | null;
  /** Filtre CSS des effets de clip, appliqué avant l’étalonnage. */
  filter: string;
  /** Flou de profondeur de champ. */
  blurPx: number;
  zIndex: number;
  blendMode: string;
  transition?: CompositorTransition;
}

export interface CompositorFrameState {
  width: number;
  height: number;
  /** Résolution du canevas par rapport à la composition (qualité d’aperçu). */
  pixelRatio?: number;
  layers: CompositorLayer[];
}

const LAYER_VERTEX = `#version 300 es
in vec2 a_pos;
uniform vec2 u_res;
uniform vec3 u_mx;
uniform vec3 u_my;
out vec2 v_box;
void main() {
  vec3 p = vec3(a_pos * u_res, 1.0);
  vec2 world = vec2(dot(u_mx, p), dot(u_my, p));
  gl_Position = vec4(world / u_res * 2.0 - 1.0, 0.0, 1.0);
  gl_Position.y = -gl_Position.y;
  v_box = a_pos;
}`;

/** Passes plein cadre : `v_uv.y` descend, comme dans la scène. */
const SCREEN_VERTEX = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  gl_Position = vec4(a_pos.x * 2.0 - 1.0, 1.0 - a_pos.y * 2.0, 0.0, 1.0);
  v_uv = a_pos;
}`;

/** Les textures de rendu sont stockées tête en bas : ce préfixe rétablit l’axe vertical. */
const flipSamples = (source: string) =>
  source.replace(/texture\((\w+), (\w+(?:\.\w+)?)\)/g, 'texture($1, vec2($2.x, 1.0 - $2.y))');

const BLUR_FRAGMENT = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;
uniform sampler2D u_tex;
uniform vec2 u_step;
uniform float u_sigma;
void main() {
  int radius = int(ceil(min(u_sigma * 3.0, 64.0)));
  vec4 sum = vec4(0.0);
  float total = 0.0;
  for (int i = -radius; i <= radius; i += 1) {
    float w = exp(-0.5 * float(i * i) / (u_sigma * u_sigma));
    vec2 uv = v_uv + u_step * float(i);
    sum += texture(u_tex, uv) * w;
    total += w;
  }
  outColor = sum / total;
}`;

const BLEND_MODES = [
  'normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn',
  'hard-light', 'soft-light', 'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity', 'plus-lighter',
];

/** Formules W3C « Compositing and Blending », pour rester identique à `mix-blend-mode`. */
const BLEND_FRAGMENT = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;
uniform sampler2D u_tex;
uniform sampler2D u_backdrop;
uniform int u_mode;
float lum(vec3 c) { return dot(c, vec3(0.3, 0.59, 0.11)); }
float sat(vec3 c) { return max(max(c.r, c.g), c.b) - min(min(c.r, c.g), c.b); }
vec3 clipColor(vec3 c) {
  float l = lum(c);
  float n = min(min(c.r, c.g), c.b);
  float x = max(max(c.r, c.g), c.b);
  if (n < 0.0) c = l + (c - l) * l / max(l - n, 1e-5);
  if (x > 1.0) c = l + (c - l) * (1.0 - l) / max(x - l, 1e-5);
  return c;
}
vec3 setLum(vec3 c, float l) { return clipColor(c + l - lum(c)); }
vec3 setSat(vec3 c, float s) {
  float n = min(min(c.r, c.g), c.b);
  float x = max(max(c.r, c.g), c.b);
  return x > n ? (c - n) * s / (x - n) : vec3(0.0);
}
float blend1(float b, float s) {
  if (u_mode == 1) return b * s;
  if (u_mode == 2) return b + s - b * s;
  if (u_mode == 3) return b <= 0.5 ? 2.0 * b * s : 1.0 - 2.0 * (1.0 - b) * (1.0 - s);
  if (u_mode == 4) return min(b, s);
  if (u_mode == 5) return max(b, s);
  if (u_mode == 6) return b <= 0.0 ? 0.0 : s >= 1.0 ? 1.0 : min(1.0, b / (1.0 - s));
  if (u_mode == 7) return b >= 1.0 ? 1.0 : s <= 0.0 ? 0.0 : 1.0 - min(1.0, (1.0 - b) / s);
  if (u_mode == 8) return s <= 0.5 ? 2.0 * b * s : 1.0 - 2.0 * (1.0 - b) * (1.0 - s);
  if (u_mode == 9) {
    if (s <= 0.5) return b - (1.0 - 2.0 * s) * b * (1.0 - b);
    float d = b <= 0.25 ? ((16.0 * b - 12.0) * b + 4.0) * b : sqrt(b);
    return b + (2.0 * s - 1.0) * (d - b);
  }
  if (u_mode == 10) return abs(b - s);
  if (u_mode == 11) return b + s - 2.0 * b * s;
  return s;
}
void main() {
  vec4 s = texture(u_tex, v_uv);
  vec4 b = texture(u_backdrop, v_uv);
  if (u_mode == 16) { outColor = min(s + b, vec4(1.0)); return; }
  vec3 cs = s.a > 0.0 ? s.rgb / s.a : vec3(0.0);
  vec3 cb = b.a > 0.0 ? b.rgb / b.a : vec3(0.0);
  vec3 m;
  if (u_mode == 12) m = setLum(setSat(cs, sat(cb)), lum(cb));
  else if (u_mode == 13) m = setLum(setSat(cb, sat(cs)), lum(cb));
  else if (u_mode == 14) m = setLum(cs, lum(cb));
  else if (u_mode == 15) m = setLum(cb, lum(cs));
  else m = vec3(blend1(cb.r, cs.r), blend1(cb.g, cs.g), blend1(cb.b, cs.b));
  outColor = vec4(s.a * (1.0 - b.a) * cs + s.a * b.a * m + (1.0 - s.a) * b.rgb, s.a + b.a * (1.0 - s.a));
}`;

interface Program {
  handle: WebGLProgram;
  uniform: (name: string) => WebGLUniformLocation | null;
}

interface Target {
  texture: WebGLTexture;
  framebuffer: WebGLFramebuffer;
}

export class WebGL2Compositor {
  private gl: WebGL2RenderingContext | null = null;
  private programs: Record<'layer' | 'transition' | 'blur' | 'blend', Program> | null = null;
  private vao: WebGLVertexArrayObject | null = null;
  private sources = new Map<string, { texture: WebGLTexture; version: string }>();
  private targets: Target[] = [];
  private targetSize = '';
  private scratch: HTMLCanvasElement | null = null;
  private lost = false;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly callbacks: { onContextLost?: () => void; onContextRestored?: () => void } = {},
  ) {
    canvas.addEventListener('webglcontextlost', this.handleLost);
    canvas.addEventListener('webglcontextrestored', this.handleRestored);
    this.init();
  }

  isAvailable(): boolean {
    return !this.lost && this.programs !== null;
  }

  private handleLost = (event: Event): void => {
    event.preventDefault();
    this.lost = true;
    this.forgetGpuObjects();
    this.callbacks.onContextLost?.();
  };

  private handleRestored = (): void => {
    this.lost = false;
    this.init();
    this.callbacks.onContextRestored?.();
  };

  private forgetGpuObjects(): void {
    this.programs = null;
    this.vao = null;
    this.sources.clear();
    this.targets = [];
    this.targetSize = '';
  }

  private init(): void {
    const gl = this.canvas.getContext('webgl2', {
      alpha: true,
      antialias: false,
      premultipliedAlpha: true,
      // La capture d’export lit le canevas après le rendu de la page.
      preserveDrawingBuffer: true,
    });
    this.gl = gl;
    if (!gl) return;
    const layer = this.link(LAYER_VERTEX, VISUAL_FX_WEBGL2_FRAGMENT_SHADER);
    const transition = this.link(SCREEN_VERTEX, flipSamples(TRANSITION_FRAGMENT_SHADER));
    const blur = this.link(SCREEN_VERTEX, flipSamples(BLUR_FRAGMENT));
    const blend = this.link(SCREEN_VERTEX, flipSamples(BLEND_FRAGMENT));
    if (!layer || !transition || !blur || !blend) return;
    this.programs = { layer, transition, blur, blend };
    this.vao = gl.createVertexArray();
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  }

  private link(vertex: string, fragment: string): Program | null {
    const gl = this.gl;
    const handle = gl?.createProgram();
    if (!gl || !handle) return null;
    for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
      const shader = gl.createShader(type);
      if (!shader) return null;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        console.error('[compositeur] shader refusé :', gl.getShaderInfoLog(shader));
        return null;
      }
      gl.attachShader(handle, shader);
      gl.deleteShader(shader);
    }
    gl.bindAttribLocation(handle, 0, 'a_pos');
    gl.linkProgram(handle);
    if (!gl.getProgramParameter(handle, gl.LINK_STATUS)) return null;
    const cache = new Map<string, WebGLUniformLocation | null>();
    return {
      handle,
      uniform: (name) => {
        if (!cache.has(name)) cache.set(name, gl.getUniformLocation(handle, name));
        return cache.get(name) ?? null;
      },
    };
  }

  private newTexture(gl: WebGL2RenderingContext): WebGLTexture {
    const texture = gl.createTexture() as WebGLTexture;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    return texture;
  }

  /** Cinq cibles suffisent : accumulation, copie, couche A, couche B et flou. */
  private ensureTargets(gl: WebGL2RenderingContext, width: number, height: number): void {
    const size = `${width}x${height}`;
    if (this.targetSize === size) return;
    for (const target of this.targets) {
      gl.deleteTexture(target.texture);
      gl.deleteFramebuffer(target.framebuffer);
    }
    this.targets = Array.from({ length: 5 }, () => {
      const texture = this.newTexture(gl);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      const framebuffer = gl.createFramebuffer() as WebGLFramebuffer;
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      return { texture, framebuffer };
    });
    this.targetSize = size;
  }

  /** Les filtres CSS (ombre, halo, flou, sépia…) sont peints par le navigateur, puis envoyés. */
  private filtered(layer: CompositorLayer, width: number, height: number): TexImageSource {
    this.scratch ??= this.canvas.ownerDocument.createElement('canvas');
    this.scratch.width = width;
    this.scratch.height = height;
    const ctx = this.scratch.getContext('2d');
    if (!ctx) return layer.source;
    const [x, y, w, h] = layer.mediaRect;
    ctx.filter = layer.filter;
    ctx.drawImage(layer.source as CanvasImageSource, x * width, y * height, w * width, h * height);
    return this.scratch;
  }

  private upload(gl: WebGL2RenderingContext, layer: CompositorLayer, width: number, height: number): WebGLTexture {
    const version = `${layer.version}|${layer.filter}`;
    let entry = this.sources.get(layer.id);
    if (!entry) {
      entry = { texture: this.newTexture(gl), version: '' };
      this.sources.set(layer.id, entry);
    }
    if (entry.version !== version) {
      gl.bindTexture(gl.TEXTURE_2D, entry.texture);
      const pixels = layer.filter ? this.filtered(layer, width, height) : layer.source;
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      entry.version = version;
    }
    return entry.texture;
  }

  private bind(gl: WebGL2RenderingContext, program: Program, target: Target | null, textures: Record<string, WebGLTexture>): void {
    gl.bindFramebuffer(gl.FRAMEBUFFER, target?.framebuffer ?? null);
    gl.useProgram(program.handle);
    Object.entries(textures).forEach(([name, texture], unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.uniform1i(program.uniform(name), unit);
    });
    gl.activeTexture(gl.TEXTURE0);
  }

  private clear(gl: WebGL2RenderingContext, target: Target): void {
    gl.bindFramebuffer(gl.FRAMEBUFFER, target.framebuffer);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }

  private drawLayer(gl: WebGL2RenderingContext, layer: CompositorLayer, state: CompositorFrameState, target: Target): void {
    const program = (this.programs as NonNullable<typeof this.programs>).layer;
    const texture = this.upload(gl, layer, this.canvas.width, this.canvas.height);
    const u = program.uniform;
    this.bind(gl, program, target, { u_tex: texture });
    const [a, b, c, d, e, f] = layer.matrix;
    gl.uniform2f(u('u_res'), state.width, state.height);
    gl.uniform3f(u('u_mx'), a, c, e);
    gl.uniform3f(u('u_my'), b, d, f);
    gl.uniform2f(u('u_boxPx'), state.width, state.height);
    gl.uniform4fv(u('u_mediaRect'), layer.filter ? [0, 0, 1, 1] : layer.mediaRect);
    gl.uniform4fv(u('u_vignetteRect'), layer.vignetteRect);
    gl.uniform1f(u('u_opacity'), layer.opacity);
    const grade = layer.grade;
    for (const key of ['exposure', 'contrast', 'saturation', 'temperature', 'highlights', 'shadows', 'vignette', 'fade'] as const) {
      gl.uniform1f(u(`u_${key}`), grade?.[key] ?? 0);
    }
    gl.uniform1f(u('u_intensity'), grade ? (grade.intensity ?? 1) : 0);
    gl.uniform1i(u('u_maskShape'), layer.mask?.shape ?? 0);
    gl.uniform4fv(u('u_maskRect'), layer.mask?.rect ?? [0, 0, 1, 1]);
    gl.uniform1f(u('u_maskRadius'), layer.mask?.radius ?? 0);
    gl.uniform1f(u('u_maskFeather'), layer.mask?.feather ?? 0);
    gl.uniform1i(u('u_maskInvert'), layer.mask?.invert ? 1 : 0);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  /** Flou gaussien séparable, en pixels de la composition. */
  private blur(gl: WebGL2RenderingContext, target: Target, spare: Target, sigmaPx: number): void {
    const program = (this.programs as NonNullable<typeof this.programs>).blur;
    gl.disable(gl.BLEND);
    for (const [from, to, dx, dy] of [
      [target, spare, 1 / this.canvas.width, 0],
      [spare, target, 0, 1 / this.canvas.height],
    ] as const) {
      this.bind(gl, program, to, { u_tex: from.texture });
      gl.uniform2f(program.uniform('u_step'), dx, dy);
      gl.uniform1f(program.uniform('u_sigma'), Math.max(0.1, sigmaPx));
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    gl.enable(gl.BLEND);
  }

  renderFrame(state: CompositorFrameState): boolean {
    const gl = this.gl;
    const programs = this.programs;
    if (!gl || !programs || this.lost) return false;
    const ratio = state.pixelRatio ?? 1;
    const width = Math.max(1, Math.round(state.width * ratio));
    const height = Math.max(1, Math.round(state.height * ratio));
    if (this.canvas.width !== width) this.canvas.width = width;
    if (this.canvas.height !== height) this.canvas.height = height;
    this.ensureTargets(gl, width, height);
    const [accum, copy, layerA, layerB, spare] = this.targets;
    gl.viewport(0, 0, width, height);
    gl.bindVertexArray(this.vao);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.clear(gl, accum);

    const live = new Set(state.layers.map((layer) => layer.id));
    for (const [id, entry] of this.sources) {
      if (live.has(id)) continue;
      gl.deleteTexture(entry.texture);
      this.sources.delete(id);
    }

    const prepare = (layer: CompositorLayer | undefined, target: Target, extraBlur: number) => {
      this.clear(gl, target);
      if (!layer) return;
      this.drawLayer(gl, layer, state, target);
      const sigma = Math.hypot(layer.blurPx, extraBlur) * ratio;
      if (sigma > 0.1) this.blur(gl, target, spare, sigma);
    };

    for (const layer of state.layers) {
      const tr = layer.transition;
      let source: Target = layerA;
      if (tr) {
        const partner = state.layers.find((other) => other !== layer && other.transition?.key === tr.key);
        // Le couple est dessiné une seule fois, à la place du plan entrant.
        if (tr.role === 'from' && partner) continue;
        const [from, to] = tr.role === 'to' ? [partner, layer] : [layer, undefined];
        const soften = tr.kind === 'blur_dissolve' ? (1 - Math.abs(tr.progress * 2 - 1)) * 12 : 0;
        prepare(from, layerA, soften);
        prepare(to, layerB, soften);
        this.clear(gl, copy);
        this.bind(gl, programs.transition, copy, { u_texA: layerA.texture, u_texB: layerB.texture });
        gl.uniform1i(programs.transition.uniform('u_transitionKind'), Math.max(0, TRANSITION_KINDS.findIndex((kind) => kind === tr.kind)));
        gl.uniform1f(programs.transition.uniform('u_progress'), tr.progress);
        gl.disable(gl.BLEND);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        gl.enable(gl.BLEND);
        source = copy;
      } else {
        prepare(layer, layerA, 0);
      }
      this.blendOnto(gl, programs.blend, source, accum, layerB, layer.blendMode);
    }

    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, accum.framebuffer);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    gl.bindVertexArray(null);
    return gl.getError() === gl.NO_ERROR;
  }

  private blendOnto(gl: WebGL2RenderingContext, program: Program, source: Target, accum: Target, backdrop: Target, mode: string): void {
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, accum.framebuffer);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, backdrop.framebuffer);
    gl.blitFramebuffer(0, 0, this.canvas.width, this.canvas.height, 0, 0, this.canvas.width, this.canvas.height, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    this.bind(gl, program, accum, { u_tex: source.texture, u_backdrop: backdrop.texture });
    gl.uniform1i(program.uniform('u_mode'), Math.max(0, BLEND_MODES.indexOf(mode)));
    gl.disable(gl.BLEND);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.enable(gl.BLEND);
  }

  dispose(): void {
    this.canvas.removeEventListener('webglcontextlost', this.handleLost);
    this.canvas.removeEventListener('webglcontextrestored', this.handleRestored);
    const gl = this.gl;
    if (gl && !this.lost) {
      for (const entry of this.sources.values()) gl.deleteTexture(entry.texture);
      for (const target of this.targets) {
        gl.deleteTexture(target.texture);
        gl.deleteFramebuffer(target.framebuffer);
      }
      for (const program of Object.values(this.programs ?? {})) gl.deleteProgram(program.handle);
      if (this.vao) gl.deleteVertexArray(this.vao);
    }
    this.forgetGpuObjects();
    this.gl = null;
  }
}
