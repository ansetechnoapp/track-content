<script lang="ts">
  import type { Snippet } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { studio } from '../../../lib/studio.svelte';
  import { studioProxies } from '../../../lib/studio/studioProxies.svelte';
  import { WebGL2Compositor } from '../../../lib/studio/webgl2Compositor';
  import type { ExtendedComposition, TextTreatmentEntry } from '../../../lib/studio.svelte';
  import type { VectorRigSpec } from '../../../lib/types';
  import MotionStageAtmosphereOverlay from '../motion-workspace/MotionStageAtmosphereOverlay.svelte';
  import PreviewGuidesOverlay from './PreviewGuidesOverlay.svelte';
  import { boxStyleCss, buildTextTreatmentCss, fitModeForClip } from './previewHelpers';
  import { computeVideoTargetSec } from './previewMediaSync';
  import type { StageVisualLayer } from './previewStageModel';
  import type { LiveTransformDraft, PreviewOverlayPrefs, SnapGuideLine } from './previewTransformHelpers';
  import { renderVectorRigToSvgMarkup } from './previewVectorRig';

  function assetCacheKey(path: string): string | number | undefined {
    const match = comp?.assets?.find((a) => a.path === path);
    return match?.sha256 ? match.sha256.slice(0, 12) : comp?.revision;
  }

  let {
    comp,
    playheadUs,
    playing,
    isSuspendedByExpanded,
    stageScale,
    stageFrameEl,
    activeVisualLayers,
    primaryVisual,
    activeGraphics,
    activeTexts,
    activeQuizzes,
    textTreatmentMap,
    activeBgMode,
    maxVignette,
    previewQuality,
    anyLoading,
    firstError,
    liveTransformDraft,
    editingTextClipId,
    liveVectorRigOverride,
    overlayPrefs,
    snapGuides,
    blurVideoEl = $bindable<HTMLVideoElement | null>(null),
    onRegisterVideoEl,
    onClipLoadState,
    layerTransformStyle,
    overlayKeyframeStyle,
    isVideoLayerMuted,
    sceneLayer,
  }: {
    comp: ExtendedComposition;
    playheadUs: number;
    playing: boolean;
    isSuspendedByExpanded: boolean;
    stageScale: number;
    stageFrameEl: HTMLElement | null;
    activeVisualLayers: StageVisualLayer[];
    primaryVisual: StageVisualLayer | null;
    activeGraphics: ExtendedComposition['graphic_clips'];
    activeTexts: ExtendedComposition['text_clips'];
    activeQuizzes: ExtendedComposition['quiz_clips'];
    textTreatmentMap: Map<string, TextTreatmentEntry>;
    activeBgMode: string;
    maxVignette: number;
    previewQuality: 'full' | 'half' | 'quarter';
    anyLoading: boolean;
    firstError: string;
    liveTransformDraft: LiveTransformDraft | null;
    editingTextClipId: string | null;
    liveVectorRigOverride: { clipId: string; rig: VectorRigSpec } | null;
    overlayPrefs: PreviewOverlayPrefs;
    snapGuides: SnapGuideLine[];
    blurVideoEl?: HTMLVideoElement | null;
    onRegisterVideoEl: (clipId: string, node: HTMLVideoElement | null) => void;
    onClipLoadState: (clipId: string, loading: boolean, error?: string | null) => void;
    layerTransformStyle: (layer: StageVisualLayer) => string;
    overlayKeyframeStyle: (clipId: string, startUs: number, trackId: string) => string;
    isVideoLayerMuted: (layer: StageVisualLayer) => boolean;
    /** Scène vivante, empilée ici parmi les médias pour respecter l'ordre réel des pistes. */
    sceneLayer?: Snippet;
  } = $props();

  let webglCanvasEl: HTMLCanvasElement | undefined = $state();
  let webglCompositor: WebGL2Compositor | null = null;

  $effect(() => {
    if (!webglCanvasEl) return;
    const compInstance = new WebGL2Compositor(webglCanvasEl);
    webglCompositor = compInstance;
    return () => {
      compInstance.dispose();
      webglCompositor = null;
    };
  });

  function bindVideo(node: HTMLVideoElement, clipId: string) {
    onRegisterVideoEl(clipId, node);
    return {
      destroy() {
        onRegisterVideoEl(clipId, null);
      },
    };
  }
</script>

<div class="stage-clip-mask">
  <MotionStageAtmosphereOverlay layer="backdrop" {comp} {playheadUs} {stageFrameEl} />
  {#if primaryVisual && activeBgMode === 'blur'}
    {#if primaryVisual.kind === 'image'}
      <img class="stage-layer-blur-bg" src={bridge.mediaUrl(primaryVisual.path, assetCacheKey(primaryVisual.path))} crossorigin="anonymous" alt="" />
    {:else}
      {@const resolvedBlurPath = studioProxies.resolvePlaybackPath(primaryVisual.path, studio.previewQuality)}
      <video
        bind:this={blurVideoEl}
        class="stage-layer-blur-bg"
        muted
        playsinline
        preload="auto"
        crossorigin="anonymous"
        src={bridge.mediaUrl(resolvedBlurPath, assetCacheKey(primaryVisual.path))}
        onerror={() => {
          if (resolvedBlurPath !== primaryVisual.path) {
            studioProxies.markProxyFailed(resolvedBlurPath);
          }
        }}
        onloadedmetadata={(e) => {
          const el = e.currentTarget;
          const clipRate = comp?.video_playback_rates?.[primaryVisual.clipId] ?? 1.0;
          try {
            el.currentTime = computeVideoTargetSec(playheadUs, primaryVisual.startUs, primaryVisual.sourceInUs, clipRate);
          } catch {
            // ignore
          }
          if (playing && !isSuspendedByExpanded) {
            void el.play().catch(() => undefined);
          }
        }}
      ></video>
    {/if}
  {/if}

  {#each activeVisualLayers as layer (layer.clipId)}
    {#if layer.kind === 'image'}
      <img
        data-clip-id={layer.clipId}
        class="stage-layer-media"
        crossorigin="anonymous"
        class:cover={fitModeForClip(comp, layer.clipId) === 'cover'}
        style={layerTransformStyle(layer)}
        src={bridge.mediaUrl(layer.path, assetCacheKey(layer.path))}
        alt="Aperçu visuel"
        onload={() => onClipLoadState(layer.clipId, false, null)}
        onerror={() =>
          onClipLoadState(
            layer.clipId,
            false,
            `Média introuvable ou illisible : ${layer.path.split(/[\\/]/).pop() ?? layer.clipId}`,
          )}
      />
    {:else}
      {@const resolvedLayerPath = studioProxies.resolvePlaybackPath(layer.path, studio.previewQuality)}
      <video
        use:bindVideo={layer.clipId}
        class="stage-layer-media"
        class:cover={fitModeForClip(comp, layer.clipId) === 'cover'}
        style={layerTransformStyle(layer)}
        src={bridge.mediaUrl(resolvedLayerPath, assetCacheKey(layer.path))}
        preload="auto"
        crossorigin="anonymous"
        muted={isVideoLayerMuted(layer)}
        playsinline
        onloadstart={() => onClipLoadState(layer.clipId, true)}
        onwaiting={() => onClipLoadState(layer.clipId, true)}
        oncanplay={(e) => {
          onClipLoadState(layer.clipId, false, null);
          if (playing && !isSuspendedByExpanded && e.currentTarget.paused) {
            void e.currentTarget.play().catch(() => undefined);
          }
        }}
        onloadedmetadata={(e) => {
          const el = e.currentTarget;
          const clipRate = comp?.video_playback_rates?.[layer.clipId] ?? 1.0;
          try {
            el.currentTime = computeVideoTargetSec(playheadUs, layer.startUs, layer.sourceInUs, clipRate);
          } catch {
            // ignore
          }
          if (playing && !isSuspendedByExpanded) {
            void el.play().catch(() => undefined);
          }
        }}
        onerror={() => {
          if (resolvedLayerPath !== layer.path) {
            studioProxies.markProxyFailed(resolvedLayerPath);
            return;
          }
          onClipLoadState(
            layer.clipId,
            false,
            `Média introuvable ou illisible : ${layer.path.split(/[\\/]/).pop() ?? layer.clipId}`,
          );
        }}
      ></video>
    {/if}
  {/each}

  {@render sceneLayer?.()}

  {#if maxVignette > 0}
    <div class="stage-vignette-overlay" style="opacity:{maxVignette}"></div>
  {/if}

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

  {#each activeGraphics as g (g.clip_id)}
    {@const gLeft = liveTransformDraft?.clipId === g.clip_id && liveTransformDraft?.xPercent !== undefined ? liveTransformDraft.xPercent : g.x_percent}
    {@const gTop = liveTransformDraft?.clipId === g.clip_id && liveTransformDraft?.yPercent !== undefined ? liveTransformDraft.yPercent : g.y_percent}
    {@const gLocalUs = Math.max(0, playheadUs - g.start_us)}
    {@const gProg = g.duration_us > 0 ? Math.min(1, gLocalUs / g.duration_us) : 0}
    {@const gIntro = Math.min(1, gLocalUs / Math.min(500_000, Math.max(1, g.duration_us * 0.35)))}
    {@const activeRig = liveVectorRigOverride?.clipId === g.clip_id ? liveVectorRigOverride?.rig : g.box_style?.vector_rig}
    <div
      data-clip-id={g.clip_id}
      class="stage-graphic-overlay"
      style="
        left:{gLeft}%;
        top:{gTop}%;
        color:{g.color_hex};
        {overlayKeyframeStyle(g.clip_id, g.start_us, g.track_id)}
        {boxStyleCss(g.box_style, stageScale)}
        {activeRig ? `width:${g.box_style?.width_percent ?? 28}%;height:${g.box_style?.height_percent ?? 28}%;background:transparent;border:none;` : ''}
      "
    >
      {#if activeRig}
        {@html renderVectorRigToSvgMarkup(activeRig, g.color_hex, gProg, gIntro)}
      {/if}
      {#if g.placeholder_label}
        <span>{g.placeholder_label}</span>
      {/if}
    </div>
  {/each}

  {#each activeTexts as tx (tx.clip_id)}
    {@const txLeft = liveTransformDraft?.clipId === tx.clip_id && liveTransformDraft?.xPercent !== undefined ? liveTransformDraft.xPercent : tx.x_percent}
    {@const txTop = liveTransformDraft?.clipId === tx.clip_id && liveTransformDraft?.yPercent !== undefined ? liveTransformDraft.yPercent : tx.y_percent}
    {@const txTreatment = textTreatmentMap.get(tx.clip_id)}
    <div
      data-clip-id={tx.clip_id}
      class="stage-text-overlay"
      class:plain={!tx.box_style && !txTreatment?.background}
      style="
        left:{txLeft}%;
        top:{txTop}%;
        color:{tx.color_hex};
        font-size:{Math.max(10, Math.round(tx.font_size_px * stageScale))}px;
        font-weight:{tx.bold ? 800 : 500};
        text-align:{tx.alignment || 'center'};
        {editingTextClipId === tx.clip_id ? 'visibility:hidden;' : ''}
        {overlayKeyframeStyle(tx.clip_id, tx.start_us, tx.track_id)}
        {(tx.box_style?.background_color_hex || txTreatment?.background) && !txTreatment?.shadow ? 'text-shadow:none;' : ''}
        {boxStyleCss(tx.box_style, stageScale)}
        {buildTextTreatmentCss(txTreatment, stageScale)}
      "
    >
      {tx.text}
    </div>
  {/each}

  {#each activeQuizzes as quiz (quiz.clip_id)}
    <div
      data-clip-id={quiz.clip_id}
      class="stage-quiz-card"
      style="
        left:50%;
        top:50%;
        {overlayKeyframeStyle(quiz.clip_id, quiz.start_us, quiz.track_id)}
        background:{quiz.background_color || '#121822'};
        border-color:{quiz.accent_color || 'var(--accent)'};
      "
    >
      <div style="font-size:10px; font-weight:700; color:{quiz.accent_color || 'var(--accent)'};">QUIZ</div>
      <div style="font-size:13px; font-weight:700; color:#f0f2f7;">
        {quiz.draft?.question || 'Question du quiz'}
      </div>
    </div>
  {/each}

  <MotionStageAtmosphereOverlay layer="lights" {comp} {playheadUs} {stageFrameEl} />
  <PreviewGuidesOverlay
    prefs={overlayPrefs}
    compWidth={comp.width}
    compHeight={comp.height}
    {snapGuides}
  />
</div>
