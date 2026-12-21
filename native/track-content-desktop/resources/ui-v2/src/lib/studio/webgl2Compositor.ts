/**
 * Unified single-pass WebGL 2 compositor for Track Content Studio preview.
 * Uses pooled off-DOM <video> elements and handles context loss/restoration.
 */

export interface CompositorLayer {
  id: string;
  kind: 'video' | 'image' | 'overlay';
  source: TexImageSource | null;
  opacity: number;
  x: number;
  y: number;
  scaleX: number;
  scaleY: number;
  rotationRad: number;
  zIndex: number;
  blendMode?: 'normal' | 'screen' | 'multiply';
}

export interface CompositorFrameState {
  width: number;
  height: number;
  backgroundRgba: [number, number, number, number];
  layers: CompositorLayer[];
}

const VERTEX_SHADER_SRC = `#version 300 es
in vec2 a_pos;
in vec2 a_uv;
uniform vec4 u_transform;
uniform vec2 u_offset;
uniform vec2 u_resolution;
out vec2 v_uv;
void main() {
  vec2 scaled = a_pos * u_transform.xy;
  float c = u_transform.z;
  float s = u_transform.w;
  vec2 rotated = vec2(scaled.x * c - scaled.y * s, scaled.x * s + scaled.y * c);
  vec2 world = rotated + u_offset;
  vec2 clip = (world / u_resolution) * 2.0 - 1.0;
  gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
  v_uv = a_uv;
}`;

const FRAGMENT_SHADER_SRC = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_tex;
uniform float u_opacity;
out vec4 outColor;
void main() {
  vec4 c = texture(u_tex, v_uv);
  outColor = vec4(c.rgb, c.a * u_opacity);
}`;

const VIDEO_POOL_SIZE = 3;

function compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

export class WebGL2Compositor {
  private canvas: HTMLCanvasElement;
  private gl: WebGL2RenderingContext | null = null;
  private program: WebGLProgram | null = null;
  private vao: WebGLVertexArrayObject | null = null;
  private textureCache = new Map<string, WebGLTexture>();
  private videoPool: HTMLVideoElement[] = [];
  private contextLost = false;
  private onContextLostCb: (() => void) | null = null;
  private onContextRestoredCb: (() => void) | null = null;

  constructor(
    canvas: HTMLCanvasElement,
    callbacks?: { onContextLost?: () => void; onContextRestored?: () => void },
  ) {
    this.canvas = canvas;
    this.onContextLostCb = callbacks?.onContextLost ?? null;
    this.onContextRestoredCb = callbacks?.onContextRestored ?? null;

    this.canvas.addEventListener('webglcontextlost', this.handleContextLost, false);
    this.canvas.addEventListener('webglcontextrestored', this.handleContextRestored, false);

    this.initPool();
    this.initGl();
  }

  private initPool(): void {
    for (let i = 0; i < VIDEO_POOL_SIZE; i += 1) {
      const video = document.createElement('video');
      video.muted = true;
      video.playsInline = true;
      video.preload = 'auto';
      this.videoPool.push(video);
    }
  }

  acquirePooledVideo(slotIndex: number): HTMLVideoElement {
    return this.videoPool[Math.abs(slotIndex) % this.videoPool.length];
  }

  private initGl(): void {
    const gl = this.canvas.getContext('webgl2', {
      alpha: true,
      antialias: true,
      premultipliedAlpha: false,
      preserveDrawingBuffer: false,
    });
    if (!gl) return;
    this.gl = gl;

    const vs = compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER_SRC);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAGMENT_SHADER_SRC);
    if (!vs || !fs) return;

    const program = gl.createProgram();
    if (!program) return;
    gl.attachShader(program, vs);
    gl.attachShader(program, fs);
    gl.linkProgram(program);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      gl.deleteProgram(program);
      return;
    }
    this.program = program;

    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const quad = new Float32Array([
      -0.5, -0.5, 0, 0,
       0.5, -0.5, 1, 0,
      -0.5,  0.5, 0, 1,
       0.5,  0.5, 1, 1,
    ]);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, quad, gl.STATIC_DRAW);

    const posLoc = gl.getAttribLocation(program, 'a_pos');
    const uvLoc = gl.getAttribLocation(program, 'a_uv');
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 16, 0);
    gl.enableVertexAttribArray(uvLoc);
    gl.vertexAttribPointer(uvLoc, 2, gl.FLOAT, false, 16, 8);
    gl.bindVertexArray(null);
    this.vao = vao;

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  private handleContextLost = (event: Event): void => {
    event.preventDefault();
    this.contextLost = true;
    this.textureCache.clear();
    this.onContextLostCb?.();
  };

  private handleContextRestored = (): void => {
    this.contextLost = false;
    this.initGl();
    this.onContextRestoredCb?.();
  };

  private getOrCreateTexture(id: string): WebGLTexture | null {
    const gl = this.gl;
    if (!gl) return null;
    const existing = this.textureCache.get(id);
    if (existing) return existing;
    const tex = gl.createTexture();
    if (!tex) return null;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    this.textureCache.set(id, tex);
    return tex;
  }

  isAvailable(): boolean {
    return !this.contextLost && this.gl !== null && this.program !== null;
  }

  renderFrame(state: CompositorFrameState): boolean {
    const gl = this.gl;
    if (!gl || !this.program || !this.vao || this.contextLost) return false;

    if (this.canvas.width !== state.width || this.canvas.height !== state.height) {
      this.canvas.width = state.width;
      this.canvas.height = state.height;
    }

    gl.viewport(0, 0, state.width, state.height);
    const [r, g, b, a] = state.backgroundRgba;
    gl.clearColor(r, g, b, a);
    gl.clear(gl.COLOR_BUFFER_BIT);

    gl.useProgram(this.program);
    gl.bindVertexArray(this.vao);

    const uTransform = gl.getUniformLocation(this.program, 'u_transform');
    const uOffset = gl.getUniformLocation(this.program, 'u_offset');
    const uResolution = gl.getUniformLocation(this.program, 'u_resolution');
    const uOpacity = gl.getUniformLocation(this.program, 'u_opacity');
    const uTex = gl.getUniformLocation(this.program, 'u_tex');

    gl.uniform2f(uResolution, state.width, state.height);
    gl.uniform1i(uTex, 0);

    const sorted = [...state.layers].sort((aLayer, bLayer) => aLayer.zIndex - bLayer.zIndex);
    for (const layer of sorted) {
      if (!layer.source || layer.opacity <= 0) continue;
      const tex = this.getOrCreateTexture(layer.id);
      if (!tex) continue;
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, layer.source);

      const cosR = Math.cos(layer.rotationRad);
      const sinR = Math.sin(layer.rotationRad);
      gl.uniform4f(uTransform, layer.scaleX, layer.scaleY, cosR, sinR);
      gl.uniform2f(uOffset, layer.x, layer.y);
      gl.uniform1f(uOpacity, Math.max(0, Math.min(1, layer.opacity)));
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }

    gl.bindVertexArray(null);
    return true;
  }

  dispose(): void {
    this.canvas.removeEventListener('webglcontextlost', this.handleContextLost, false);
    this.canvas.removeEventListener('webglcontextrestored', this.handleContextRestored, false);
    const gl = this.gl;
    if (gl) {
      for (const tex of this.textureCache.values()) {
        gl.deleteTexture(tex);
      }
      if (this.program) gl.deleteProgram(this.program);
      if (this.vao) gl.deleteVertexArray(this.vao);
    }
    this.textureCache.clear();
    for (const video of this.videoPool) {
      video.pause();
      video.removeAttribute('src');
      video.load();
    }
    this.videoPool = [];
    this.gl = null;
    this.program = null;
    this.vao = null;
  }
}
