<script lang="ts">
  import type { Snippet } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { buildGpuLayers, type GpuSource } from '../../../lib/scene-engine/gpuFrame';
  import { computeVisualLayerStyle, fitModeForClip, type AdjustTransform } from '../../../lib/scene-engine/layerStyles';
  import { stageContent } from '../../../lib/scene-engine/stageDom';
  import type { StageFrame } from '../../../lib/scene-engine/stageFrame';
  import { ensureStageCss } from '../../../lib/scene-engine/stageTheme';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { studioProxies } from '../../../lib/studio/studioProxies.svelte';
  import { WebGL2Compositor } from '../../../lib/studio/webgl2Compositor';
  import type { CompositionClipMask } from '../../../lib/types';
  import PreviewGuidesOverlay from './PreviewGuidesOverlay.svelte';
  import { computeVideoTargetSec } from './previewMediaSync';
  import type { StageVisualLayer } from './previewStageModel';
  import type { PreviewOverlayPrefs, SnapGuideLine } from './previewTransformHelpers';

  let {
    comp,
    frame,
    playheadUs,
    playing,
    isSuspendedByExpanded,
    stageScale,
    adjust,
    maskOverride = null,
    videoRefs,
    previewQuality,
    anyLoading,
    firstError,
    overlayPrefs,
    snapGuides,
    blurVideoEl = $bindable<HTMLVideoElement | null>(null),
    onRegisterVideoEl,
    onClipLoadState,
    isVideoLayerMuted,
    sceneLayer,
  }: {
    comp: ExtendedComposition;
    /** État de la scène à la tête de lecture, identique à celui que rejoue l’export. */
    frame: StageFrame;
    playheadUs: number;
    playing: boolean;
    isSuspendedByExpanded: boolean;
    stageScale: number;
    adjust: AdjustTransform;
    maskOverride?: { clipId: string; mask: CompositionClipMask } | null;
    videoRefs: Record<string, HTMLVideoElement>;
    previewQuality: 'full' | 'half' | 'quarter';
    anyLoading: boolean;
    firstError: string;
    overlayPrefs: PreviewOverlayPrefs;
    snapGuides: SnapGuideLine[];
    blurVideoEl?: HTMLVideoElement | null;
    onRegisterVideoEl: (clipId: string, node: HTMLVideoElement | null) => void;
    onClipLoadState: (clipId: string, loading: boolean, error?: string | null) => void;
    isVideoLayerMuted: (layer: StageVisualLayer) => boolean;
    /** Scène vivante, empilée ici parmi les médias pour respecter l'ordre réel des pistes. */
    sceneLayer?: Snippet;
  } = $props();

  let webglCanvasEl: HTMLCanvasElement | undefined = $state();
  let webglCompositor: WebGL2Compositor | null = null;
  /** Sans WebGL 2, l’aperçu retombe sur l’équivalent CSS au lieu d’un écran noir. */
  let gpuFailed = $state(false);
  /** Avance quand un média finit de se décoder : la tête de lecture, elle, n’a pas bougé. */
  let mediaTick = $state(0);
  /** Empêche de masquer les calques CSS (`opacity: 0`) avant la 1re image WebGL réellement peinte. */
  let gpuRenderedCompKey = $state('');
  let imageRefs: Record<string, HTMLImageElement> = {};

  const currentCompKey = $derived(`${comp.composition_id}:${comp.revision}`);
  const useGpu = $derived(frame.gpu && !gpuFailed);
  const gpuReadyForComp = $derived(useGpu && gpuRenderedCompKey === currentCompKey);
  const checkerboard = $derived(overlayPrefs.alphaCheckerboard && frame.background.mode !== 'solid');
  const QUALITY_RATIO = { full: 1, half: 0.5, quarter: 0.25 } as const;

  ensureStageCss(document);

  function assetCacheKey(path: string): string | number | undefined {
    const match = comp.assets.find((a) => a.path === path);
    return match?.sha256 ? match.sha256.slice(0, 12) : comp.revision;
  }

  function sourceOf(layer: StageVisualLayer): GpuSource | null {
    if (layer.kind === 'video') {
      const video = videoRefs[layer.clipId];
      if (!video || video.readyState < 2 || video.videoWidth === 0) return null;
      return { source: video, width: video.videoWidth, height: video.videoHeight, version: `${video.currentTime}#${mediaTick}` };
    }
    const image = imageRefs[layer.clipId];
    if (!image?.complete || image.naturalWidth === 0) return null;
    return { source: image, width: image.naturalWidth, height: image.naturalHeight, version: image.src };
  }

  $effect(() => {
    void mediaTick;
    const canvas = webglCanvasEl;
    if (!canvas || !useGpu || isSuspendedByExpanded) return;
    webglCompositor ??= new WebGL2Compositor(canvas, {
      onContextLost: () => {
        gpuRenderedCompKey = '';
        gpuFailed = true;
      },
      onContextRestored: () => {
        gpuFailed = false;
        mediaTick += 1;
      },
    });
    if (!webglCompositor.isAvailable()) {
      gpuFailed = true;
      return;
    }
    const layers = buildGpuLayers(comp, frame.media, playheadUs, { sourceOf, adjust, maskOverride });
    // Un média encore en décodage : on conserve le rendu CSS visible jusqu'à la 1re frame WebGL.
    if (!layers) return;
    const drawn = webglCompositor.renderFrame({
      width: comp.width,
      height: comp.height,
      pixelRatio: QUALITY_RATIO[previewQuality],
      layers,
    });
    if (drawn) {
      gpuRenderedCompKey = currentCompKey;
    } else {
      gpuRenderedCompKey = '';
      gpuFailed = true;
    }
  });

  $effect(() => () => {
    webglCompositor?.dispose();
    webglCompositor = null;
  });

  function bindVideo(node: HTMLVideoElement, clipId: string) {
    onRegisterVideoEl(clipId, node);
    return { destroy: () => onRegisterVideoEl(clipId, null) };
  }

  function bindImage(node: HTMLImageElement, clipId: string) {
    imageRefs[clipId] = node;
    return {
      destroy: () => {
        if (imageRefs[clipId] === node) delete imageRefs[clipId];
      },
    };
  }

  function layerStyle(layer: StageVisualLayer): string {
    return gpuReadyForComp ? 'opacity:0;' : computeVisualLayerStyle({ comp, layer, timeUs: playheadUs, adjust, maskOverride });
  }

  function primeVideo(el: HTMLVideoElement, layer: StageVisualLayer): void {
    const clipRate = comp.video_playback_rates?.[layer.clipId] ?? 1.0;
    const target = computeVideoTargetSec(playheadUs, layer.startUs, layer.sourceInUs, clipRate);
    try {
      // Un assignement 0 -> 0 est ignoré par Chromium tant qu'aucune frame n'a été décodée : on pousse 0.001 s.
      el.currentTime = target <= 0.001 && el.readyState < 2 ? 0.001 : target;
    } catch {
      // métadonnées pas encore prêtes
    }
    if (el.readyState >= 2) {
      mediaTick += 1;
    }
    if (playing && !isSuspendedByExpanded) void el.play().catch(() => undefined);
  }

  const missingMedia = (layer: StageVisualLayer) =>
    `Média introuvable ou illisible : ${layer.path.split(/[\\/]/).pop() ?? layer.clipId}`;
</script>

<div class="stage-clip-mask">
  <div class="stage-viewport-fit" style="transform:scale({stageScale});">
    <div
      class="stage-logical-root"
      style="width:{comp.width}px;height:{comp.height}px;background:{checkerboard ? 'transparent' : frame.background.color};"
    >
      {#if frame.backdrop}
        <div class={frame.backdrop.className} style={frame.backdrop.style} use:stageContent={frame.backdrop}></div>
      {/if}

      {#if frame.primary && frame.background.mode === 'blur'}
        {@const primary = frame.primary}
        {#if primary.kind === 'image'}
          <img class="tc-media-blur" src={bridge.mediaUrl(primary.path, assetCacheKey(primary.path))} crossorigin="anonymous" alt="" />
        {:else}
          {@const resolvedBlurPath = studioProxies.resolvePlaybackPath(primary.path, studio.previewQuality)}
          <video
            bind:this={blurVideoEl}
            class="tc-media-blur"
            muted
            playsinline
            preload="auto"
            crossorigin="anonymous"
            src={bridge.mediaUrl(resolvedBlurPath, assetCacheKey(primary.path))}
            onerror={() => {
              if (resolvedBlurPath !== primary.path) studioProxies.markProxyFailed(resolvedBlurPath);
            }}
            onloadedmetadata={(e) => primeVideo(e.currentTarget, primary)}
          ></video>
        {/if}
      {/if}

      {#each frame.media as layer (layer.clipId)}
        {#if layer.kind === 'image'}
          <img
            use:bindImage={layer.clipId}
            data-clip-id={layer.clipId}
            class="tc-media"
            crossorigin="anonymous"
            class:cover={fitModeForClip(comp, layer.clipId) === 'cover'}
            style={layerStyle(layer)}
            src={bridge.mediaUrl(layer.path, assetCacheKey(layer.path))}
            alt="Aperçu visuel"
            onload={() => {
              mediaTick += 1;
              onClipLoadState(layer.clipId, false, null);
            }}
            onerror={() => onClipLoadState(layer.clipId, false, missingMedia(layer))}
          />
        {:else}
          {@const resolvedLayerPath = studioProxies.resolvePlaybackPath(layer.path, studio.previewQuality)}
          <video
            use:bindVideo={layer.clipId}
            class="tc-media"
            class:cover={fitModeForClip(comp, layer.clipId) === 'cover'}
            style={layerStyle(layer)}
            src={bridge.mediaUrl(resolvedLayerPath, assetCacheKey(layer.path))}
            preload="auto"
            crossorigin="anonymous"
            muted={isVideoLayerMuted(layer)}
            playsinline
            onloadstart={() => onClipLoadState(layer.clipId, true)}
            onwaiting={() => onClipLoadState(layer.clipId, true)}
            onloadeddata={() => (mediaTick += 1)}
            onseeked={() => (mediaTick += 1)}
            oncanplay={(e) => {
              mediaTick += 1;
              onClipLoadState(layer.clipId, false, null);
              if (playing && !isSuspendedByExpanded && e.currentTarget.paused) {
                void e.currentTarget.play().catch(() => undefined);
              }
            }}
            onloadedmetadata={(e) => primeVideo(e.currentTarget, layer)}
            onerror={() => {
              if (resolvedLayerPath !== layer.path) {
                studioProxies.markProxyFailed(resolvedLayerPath);
                return;
              }
              onClipLoadState(layer.clipId, false, missingMedia(layer));
            }}
          ></video>
        {/if}
      {/each}

      <canvas
        bind:this={webglCanvasEl}
        width={comp.width}
        height={comp.height}
        class="stage-webgl-canvas"
        style="z-index:{frame.canvasZ};display:{gpuReadyForComp ? 'block' : 'none'};"
      ></canvas>

      {@render sceneLayer?.()}

      {#each frame.nodes as node (node.key)}
        <div class={node.className} data-clip-id={node.clipId} style={node.style} use:stageContent={node}></div>
      {/each}
    </div>
  </div>

  {#if previewQuality !== 'full'}
    <div class="stage-quality-badge mono">
      {previewQuality === 'half' ? '1/2' : '1/4'}
    </div>
  {/if}

  {#if anyLoading}
    <div class="stage-loading-pill">Chargement…</div>
  {/if}

  {#if firstError}
    <div class="stage-error-banner" role="alert">{firstError}</div>
  {/if}

  <PreviewGuidesOverlay
    prefs={overlayPrefs}
    compWidth={comp.width}
    compHeight={comp.height}
    {snapGuides}
  />
</div>
