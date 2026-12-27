/**
 * Entrée du bundle `tc-scene-engine.js`, chargé par la page d’export `tc-osr-stage.html`.
 *
 * Il rejoue le même état que l’aperçu, sans balise `<video>` : FFmpeg a déjà extrait les images
 * utiles. `next()` avance par paliers identiques, donc un sous-titre fixe n’est peint qu’une fois.
 */
import type { ExtendedComposition } from '../studio/studioTypes';
import { WebGL2Compositor } from '../studio/webgl2Compositor';
import { CodeMotionFrames } from './codeMotionFrame';
import type { StageNode } from './domOverlayMarkup';
import { buildGpuLayers, type StageMedia } from './gpuFrame';
import { computeVisualLayerStyle, fitModeForClip } from './layerStyles';
import { applyNodes } from './stageDom';
import { overlaySignatureAtFrame } from './stageEval';
import { describeStage, frameTimeUs, gradeVignetteNode, type StageFrame } from './stageFrame';
import { ensureStageCss } from './stageTheme';

interface FrameSequence {
  /** URL avec `{n}` remplacé par le numéro d’image, complété à six chiffres. */
  pattern: string;
  firstFrame: number;
  count: number;
}

export interface SpanJob {
  composition: ExtendedComposition;
  /** `overlay` : fond transparent au-dessus du plan de FFmpeg. `full` : image complète opaque. */
  mode: 'overlay' | 'full';
  startFrame: number;
  endFrame: number;
  outputWidth: number;
  outputHeight: number;
  baseClipId?: string | null;
  assetUrls: Record<string, string>;
  videoFrames: Record<string, FrameSequence>;
  codeMotionRuntimes: Record<string, string>;
}

export interface PaintedRun {
  start: number;
  duration: number;
  done: boolean;
}

const nextPaint = () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));

async function loaded(image: HTMLImageElement): Promise<void> {
  try {
    await image.decode();
  } catch {
    if (!image.complete || image.naturalWidth === 0) {
      throw new Error(`Image illisible pendant l’export : ${decodeURIComponent(image.src.split('/').pop() ?? '')}`);
    }
  }
}

class StageDrive {
  /** Le pilote par peinture lit lui-même l’image suivante : attendre l’affichage doublerait la durée. */
  waitForCommit = true;
  private job: SpanJob | null = null;
  private cursor = 0;
  private pending: { frame: number; state: StageFrame; signature: string } | null = null;
  private images = new Map<string, HTMLImageElement>();
  private blur: HTMLImageElement | null = null;
  private compositor: WebGL2Compositor | null = null;
  private codeMotion = new CodeMotionFrames({});
  private hosts: Record<'backdrop' | 'media' | 'nodes', HTMLElement> | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private root: HTMLElement | null = null;

  /** Charge un segment depuis un fichier JSON voisin (`fetch` refuse `file://`). */
  async load(url: string): Promise<void> {
    const text = await new Promise<string>((resolve, reject) => {
      const request = new XMLHttpRequest();
      request.open('GET', url);
      request.onload = () => resolve(request.responseText);
      request.onerror = () => reject(new Error('Description du segment illisible.'));
      request.send();
    });
    await this.setJob(JSON.parse(text) as SpanJob);
  }

  async setJob(job: SpanJob): Promise<void> {
    ensureStageCss(document);
    this.job = job;
    this.cursor = job.startFrame;
    this.pending = null;
    this.codeMotion = new CodeMotionFrames(job.codeMotionRuntimes ?? {});
    this.images.clear();
    this.blur = null;
    this.compositor?.dispose();
    this.compositor = null;
    this.canvas = null;
    this.root?.remove();
    const root = document.createElement('div');
    root.className = 'stage-logical-root';
    root.style.cssText = `width:${job.composition.width}px;height:${job.composition.height}px;transform:scale(${job.outputWidth / job.composition.width},${job.outputHeight / job.composition.height});`;
    const host = () => {
      const element = document.createElement('div');
      element.style.display = 'contents';
      root.appendChild(element);
      return element;
    };
    this.hosts = { backdrop: host(), media: host(), nodes: host() };
    this.root = root;
    document.body.appendChild(root);
    await document.fonts.ready;
  }

  private sourceUrl(media: StageMedia, frame: number): string {
    const job = this.job as SpanJob;
    const sequence = job.videoFrames[media.clipId];
    if (!sequence) return job.assetUrls[media.assetId] ?? '';
    const index = Math.max(0, Math.min(sequence.count - 1, frame - sequence.firstFrame));
    return sequence.pattern.replace('{n}', String(index + 1).padStart(6, '0'));
  }

  private describe(frame: number): { state: StageFrame; signature: string } {
    const job = this.job as SpanJob;
    const comp = job.composition;
    const timeUs = frameTimeUs(frame, comp.fps_num, comp.fps_den);
    const state = describeStage(comp, timeUs, { assetUrl: (id) => job.assetUrls[id] ?? '' });
    if (job.mode === 'overlay' && job.baseClipId) {
      // Ce plan et tout ce qu’il recouvre sont déjà dessinés par FFmpeg.
      const vignette = gradeVignetteNode(comp, job.baseClipId, timeUs);
      state.media = state.media.filter((entry) => entry.clipId !== job.baseClipId);
      state.backdrop = null;
      if (vignette) state.nodes.unshift(vignette);
    }
    const pictures: StageNode[] = state.media.map((entry) => ({
      key: `media:${entry.clipId}`,
      clipId: entry.clipId,
      kind: 'decor',
      className: '',
      style: state.gpu ? this.gpuSignature(state, entry, timeUs) : computeVisualLayerStyle({ comp, layer: entry, timeUs }),
      html: this.sourceUrl(entry, frame),
    }));
    const signature = overlaySignatureAtFrame(frame, () => [
      ...(state.backdrop ? [state.backdrop] : []),
      ...pictures,
      ...state.nodes,
      { key: 'fond', style: `${state.background.mode}${state.background.color}`, html: String(state.gpu) },
    ]);
    return { state, signature };
  }

  private gpuSignature(state: StageFrame, media: StageMedia, timeUs: number): string {
    const probe = { source: document.documentElement as unknown as TexImageSource, width: 1, height: 1, version: '' };
    const layers = buildGpuLayers((this.job as SpanJob).composition, state.media, timeUs, { sourceOf: () => probe }) ?? [];
    const layer = layers.find((entry) => entry.id === media.clipId);
    return JSON.stringify({ ...layer, source: null });
  }

  private image(key: string, url: string, host: HTMLElement): HTMLImageElement {
    let image = this.images.get(key);
    if (!image) {
      image = document.createElement('img');
      image.alt = '';
      image.crossOrigin = 'anonymous';
      this.images.set(key, image);
      host.appendChild(image);
    }
    if (image.getAttribute('src') !== url) image.src = url;
    return image;
  }

  private async paint(frame: number, state: StageFrame): Promise<void> {
    const job = this.job as SpanJob;
    const hosts = this.hosts as NonNullable<typeof this.hosts>;
    const comp = job.composition;
    const timeUs = frameTimeUs(frame, comp.fps_num, comp.fps_den);
    const full = job.mode === 'full';
    (this.root as HTMLElement).style.background = full ? state.background.color : 'transparent';
    applyNodes(hosts.backdrop, state.backdrop ? [state.backdrop] : []);

    const wanted = new Set(state.media.map((entry) => entry.clipId));
    const blurSource = full && state.background.mode === 'blur' ? state.primary : null;
    if (blurSource) wanted.add('fond-flou');
    for (const [key, image] of this.images) {
      if (wanted.has(key)) continue;
      image.remove();
      this.images.delete(key);
    }
    if (blurSource) {
      this.blur = this.image('fond-flou', this.sourceUrl(blurSource, frame), hosts.media);
      this.blur.className = 'tc-media-blur';
      hosts.media.prepend(this.blur);
    }
    for (const entry of state.media) {
      const image = this.image(entry.clipId, this.sourceUrl(entry, frame), hosts.media);
      image.className = `tc-media${fitModeForClip(comp, entry.clipId) === 'cover' ? ' cover' : ''}`;
      image.style.cssText = state.gpu ? 'opacity:0' : computeVisualLayerStyle({ comp, layer: entry, timeUs });
    }
    await Promise.all([...this.images.values()].map(loaded));
    if (state.gpu && state.media.length > 0) this.paintGpu(state, timeUs);
    if (this.canvas) this.canvas.style.display = state.gpu && state.media.length > 0 ? '' : 'none';

    const placed = applyNodes(hosts.nodes, state.nodes);
    const inline = Array.from(hosts.nodes.querySelectorAll('img')).filter((image) => image.getAttribute('src'));
    await Promise.all(inline.map(loaded));
    for (const node of state.nodes) {
      const host = placed.get(node.key);
      if (node.codeMotion && host) await this.codeMotion.render(host, node);
    }
    if (this.waitForCommit || state.nodes.some((node) => node.codeMotion)) await nextPaint();
  }

  private paintGpu(state: StageFrame, timeUs: number): void {
    const job = this.job as SpanJob;
    const comp = job.composition;
    if (!this.canvas) {
      this.canvas = document.createElement('canvas');
      this.canvas.className = 'stage-webgl-canvas';
      (this.hosts as NonNullable<typeof this.hosts>).media.after(this.canvas);
      this.compositor = new WebGL2Compositor(this.canvas);
    }
    this.canvas.style.zIndex = String(state.canvasZ);
    const layers = buildGpuLayers(comp, state.media, timeUs, {
      sourceOf: (entry) => {
        const image = this.images.get(entry.clipId);
        return image ? { source: image, width: image.naturalWidth, height: image.naturalHeight, version: image.src } : null;
      },
    });
    const drawn = layers && this.compositor?.renderFrame({ width: comp.width, height: comp.height, pixelRatio: job.outputWidth / comp.width, layers });
    // À l’export, un effet perdu en silence serait pire qu’un échec expliqué.
    if (!drawn) throw new Error('WebGL 2 est indisponible : transitions et étalonnages ne peuvent pas être rendus.');
  }

  /** Peint le palier suivant ; `done` signale qu’il n’y a plus rien à peindre. */
  async next(): Promise<PaintedRun> {
    const job = this.job;
    if (!job) throw new Error('Aucun segment chargé.');
    if (this.cursor >= job.endFrame) return { start: job.endFrame - job.startFrame, duration: 0, done: true };
    const start = this.cursor;
    const current = this.pending?.frame === start ? this.pending : { frame: start, ...this.describe(start) };
    let end = start + 1;
    this.pending = null;
    while (end < job.endFrame) {
      const candidate = this.describe(end);
      if (candidate.signature !== current.signature) {
        this.pending = { frame: end, ...candidate };
        break;
      }
      end += 1;
    }
    this.cursor = end;
    await this.paint(start, current.state);
    return { start: start - job.startFrame, duration: end - start, done: false };
  }

  /** Accès direct à une image du segment (contrôles visuels et tests de parité). */
  async renderSpanFrame(frameIndex: number, timeSec?: number): Promise<void> {
    const job = this.job;
    if (!job) throw new Error('Aucun segment chargé.');
    const fps = job.composition.fps_num / Math.max(1, job.composition.fps_den);
    const frame = timeSec === undefined ? job.startFrame + frameIndex : Math.round(timeSec * fps);
    await this.paint(frame, this.describe(frame).state);
  }
}

declare global {
  interface Window {
    __tcDrive?: StageDrive;
    __tcRenderSpanFrame?: (frameIndex: number, timeSec?: number) => Promise<void>;
  }
}

const drive = new StageDrive();
window.__tcDrive = drive;
window.__tcRenderSpanFrame = (frameIndex, timeSec) => drive.renderSpanFrame(frameIndex, timeSec);
