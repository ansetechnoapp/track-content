<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { audioEngine } from '../../lib/audioEngine';
  import { bridge } from '../../lib/ipc';
  import { app } from '../../lib/state.svelte';
  import { formatTimecode, studio, type TextTreatmentEntry } from '../../lib/studio.svelte';
  import type { TextClipBoxStyle } from '../../lib/types';
  import ExpandedPreviewScrubber from './preview/ExpandedPreviewScrubber.svelte';
  import PreviewGuidesOverlay from './preview/PreviewGuidesOverlay.svelte';
  import MotionStageAtmosphereOverlay from './motion-workspace/MotionStageAtmosphereOverlay.svelte';
  import PreviewHeaderBar from './preview/PreviewHeaderBar.svelte';
  import { applyStageOverlayEvaluation, applyStageVisualEvaluation } from './motion-workspace/motionStageHelpers';
  import PreviewTransformOverlay from './preview/PreviewTransformOverlay.svelte';
  import MotionVectorCanvasOverlay from './motion-workspace/MotionVectorCanvasOverlay.svelte';
  import MotionMaskOverlay from './motion-workspace/MotionMaskOverlay.svelte';
  import MotionPathOverlay from './motion-workspace/MotionPathOverlay.svelte';
  import { applyCamera25dTransform, type LiveCamera25dPreview } from './motion-workspace/motionSuperpowersHelpers';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import type { CompositionClipMask, VectorRigSpec } from '../../lib/types';
  import PreviewTransportBar from './preview/PreviewTransportBar.svelte';
  import {
    buildAudioPlaybackSpecs,
    buildTextTreatmentCss,
    computeClipEffectsStyle,
    computeSlowZoomScale,
    fitModeForClip,
  } from './preview/previewHelpers';
  import { previewLive } from './preview/previewLiveState.svelte';
  import {
    computeClipMaskCssParts,
    evaluateEffectiveClipTransform,
    renderVectorRigToSvgMarkup,
  } from './preview/previewVectorRig';
  import {
    buildStageCanvasBoxes,
    captureStageFramePng,
    resolveDraftNumber,
    type StageVisualLayer,
  } from './preview/previewStageModel';
  import {
    computeClipCurrentFrame,
    formatZoomLabel,
    readPreviewOverlayPrefs,
    writePreviewOverlayPrefs,
    type LiveTransformDraft,
    type PreviewOverlayPrefs,
    type SnapGuideLine,
    type ViewportZoomValue,
  } from './preview/previewTransformHelpers';

  let {
    expandedMode = false,
    compactMode = false,
    expandedTimeline = false,
    rhythmView = false,
    motionWorkspaceMode = false,
    wireframeMode = false,
    soloTrackIds = new Set<string>(),
    activeCanvasTool = 'select',
    liveVectorRigOverride = null,
    liveMaskOverride = null,
    showMotionPath = true,
    liveCamera25d = null,
    onCanvasToolPointerDown,
  }: {
    expandedMode?: boolean;
    compactMode?: boolean;
    expandedTimeline?: boolean;
    rhythmView?: boolean;
    motionWorkspaceMode?: boolean;
    wireframeMode?: boolean;
    soloTrackIds?: Set<string>;
    activeCanvasTool?: string;
    liveVectorRigOverride?: { clipId: string; rig: VectorRigSpec } | null;
    liveMaskOverride?: { clipId: string; mask: CompositionClipMask } | null;
    showMotionPath?: boolean;
    liveCamera25d?: LiveCamera25dPreview | null;
    onCanvasToolPointerDown?: (coords: { xPercent: number; yPercent: number; shiftKey: boolean }) => void;
  } = $props();

  let stageFrameEl = $state<HTMLElement | null>(null);
  let stageWidthPx = $state(640);
  let videoRefs = $state<Record<string, HTMLVideoElement>>({});
  let blurVideoEl = $state<HTMLVideoElement | null>(null);
  let loadingClips = $state<Record<string, boolean>>({});
  let errorClips = $state<Record<string, string>>({});

  let overlayPrefs = $state<PreviewOverlayPrefs>(readPreviewOverlayPrefs());
  let viewportZoom = $state<ViewportZoomValue>('fit');
  let panX = $state(0);
  let panY = $state(0);
  let panToolActive = $state(false);
  let isPanning = $state(false);
  let suppressNextFrameClick = false;
  let liveTransformDraft = $state<LiveTransformDraft | null>(null);
  let draftEpoch = 0;
  let snapGuides = $state<SnapGuideLine[]>([]);
  let editingTextClipId = $state<string | null>(null);

  function setLiveDraft(draft: LiveTransformDraft | null, bumpEpoch = false) {
    if (bumpEpoch) draftEpoch += 1;
    liveTransformDraft = draft;
    previewLive.draft = draft;
  }

  onDestroy(() => {
    previewLive.draft = null;
  });

  const isSuspendedByExpanded = $derived(!expandedMode && studio.expandedPreviewOpen);
  const comp = $derived(studio.activeComp);
  const interactiveCanvas = $derived(!compactMode && Boolean(comp) && !isSuspendedByExpanded);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const stageScale = $derived(comp && comp.width > 0 ? stageWidthPx / comp.width : 0.35);
  const hasPanOffset = $derived(Math.abs(panX) > 2 || Math.abs(panY) > 2);
  const zoomSurfaceStyle = $derived(
    viewportZoom === 'fit'
      ? Math.abs(panX) > 0.5 || Math.abs(panY) > 0.5
        ? `transform: translate(${panX}px, ${panY}px);`
        : ''
      : `transform: translate(${panX}px, ${panY}px) scale(${viewportZoom}); transform-origin: center center;`,
  );

  function updateOverlayPrefs(patch: Partial<PreviewOverlayPrefs>) {
    overlayPrefs = { ...overlayPrefs, ...patch };
    writePreviewOverlayPrefs(overlayPrefs);
  }

  function resetView() {
    viewportZoom = 'fit';
    panX = 0;
    panY = 0;
    panToolActive = false;
  }

  function handleViewportWheel(e: WheelEvent) {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    const cur = viewportZoom === 'fit' ? 1 : viewportZoom;
    const step = e.deltaY < 0 ? 0.15 : -0.15;
    viewportZoom = Math.max(0.25, Math.min(3.0, Math.round((cur + step) * 100) / 100));
  }

  function handleViewportPointerDown(e: PointerEvent) {
    if (e.button === 1 || (e.button === 0 && (effectivePanTool || e.altKey))) {
      e.preventDefault();
      const target = e.currentTarget as HTMLElement;
      try {
        target.setPointerCapture(e.pointerId);
      } catch {
        // ignore
      }
      isPanning = true;
      const sx = e.clientX;
      const sy = e.clientY;
      const ox = panX;
      const oy = panY;
      let moved = false;
      const onMove = (me: PointerEvent) => {
        const dx = me.clientX - sx;
        const dy = me.clientY - sy;
        if (Math.hypot(dx, dy) > 2) moved = true;
        panX = ox + dx;
        panY = oy + dy;
      };
      const onUp = () => {
        isPanning = false;
        if (moved || effectivePanTool) {
          suppressNextFrameClick = true;
          window.setTimeout(() => (suppressNextFrameClick = false), 80);
        }
        try {
          target.releasePointerCapture(e.pointerId);
        } catch {
          // ignore
        }
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onUp);
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
      window.addEventListener('pointercancel', onUp);
      return;
    }

    const targetEl = e.target as HTMLElement | null;
    if (
      e.button === 0 &&
      interactiveCanvas &&
      (targetEl === e.currentTarget || targetEl?.classList.contains('stage-zoom-surface'))
    ) {
      studio.selectClip(null);
      editingTextClipId = null;
    }
  }

  $effect(() => {
    void studio.activeCompId;
    editingTextClipId = null;
    setLiveDraft(null, true);
    snapGuides = [];
  });

  $effect(() => {
    if (!stageFrameEl) return;
    const initialW = stageFrameEl.clientWidth;
    if (initialW > 0) stageWidthPx = initialW;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w && w > 0) stageWidthPx = w;
    });
    ro.observe(stageFrameEl);
    return () => ro.disconnect();
  });

  const ratioClass = $derived.by(() => {
    if (!comp) return 'landscape';
    if (comp.width === 1920 && comp.height === 1080) return 'landscape';
    if (comp.width === 1080 && comp.height === 1920) return 'portrait';
    return 'custom';
  });

  const compHasContent = $derived.by(
    () =>
      !!comp &&
      comp.video_clips.length +
        comp.image_clips.length +
        comp.text_clips.length +
        comp.graphic_clips.length +
        comp.quiz_clips.length +
        comp.audio_clips.length >
        0,
  );

  const audioOnly = $derived.by(
    () =>
      !!comp &&
      comp.audio_clips.length > 0 &&
      comp.video_clips.length === 0 &&
      comp.image_clips.length === 0 &&
      comp.text_clips.length === 0 &&
      comp.graphic_clips.length === 0 &&
      comp.quiz_clips.length === 0,
  );

  const isDrawToolActive = $derived(
    motionWorkspaceMode && activeCanvasTool === 'text'
  );
  const isVectorOverlayActive = $derived(
    motionWorkspaceMode && interactiveCanvas && ['shape', 'pen', 'node'].includes(activeCanvasTool)
  );
  const isMaskOverlayActive = $derived(
    motionWorkspaceMode && interactiveCanvas && activeCanvasTool === 'mask'
  );
  const effectivePanTool = $derived(
    panToolActive || (motionWorkspaceMode && activeCanvasTool === 'hand')
  );

  const trackCount = $derived(comp?.tracks.length ?? 0);
  const trackIndexMap = $derived.by(() => {
    const m = new Map<string, number>();
    (comp?.tracks ?? []).forEach((tr, idx) => m.set(tr.track_id, idx));
    return m;
  });

  function trackZIndex(trackId: string): number {
    const idx = trackIndexMap.get(trackId) ?? 0;
    return Math.max(1, trackCount - idx + 2);
  }

  function isActiveAtPlayhead(t: number, startUs: number, durationUs: number): boolean {
    if (durationUs <= 0) return false;
    return t >= startUs && t < startUs + durationUs;
  }

  const visibleTrackIds = $derived(
    new Set((comp?.tracks ?? []).filter((tr) => tr.visible).map((tr) => tr.track_id)),
  );
  const mutedTrackIds = $derived(
    new Set((comp?.tracks ?? []).filter((tr) => tr.muted).map((tr) => tr.track_id)),
  );
  const disabledIds = $derived(new Set(comp?.disabled_clip_ids ?? []));
  const mutedSourceIds = $derived(new Set(comp?.source_audio_muted_clip_ids ?? []));

  const activeVisualLayers = $derived.by<StageVisualLayer[]>(() => {
    if (!comp) return [];
    const t = studio.playheadUs;
    const layers: StageVisualLayer[] = [];

    for (const v of comp.video_clips) {
      if (disabledIds.has(v.clip_id) || !visibleTrackIds.has(v.track_id)) continue;
      if (soloTrackIds.size > 0 && !soloTrackIds.has(v.track_id)) continue;
      if (isActiveAtPlayhead(t, v.start_us, v.duration_us)) {
        const asset = comp.assets.find((a) => a.asset_id === v.asset_id);
        if (asset?.path) {
          layers.push({
            kind: 'video',
            clipId: v.clip_id,
            trackId: v.track_id,
            trackIndex: trackIndexMap.get(v.track_id) ?? 0,
            path: asset.path,
            startUs: v.start_us,
            durationUs: v.duration_us,
            sourceInUs: v.source_in_us,
          });
        }
      }
    }
    for (const im of comp.image_clips) {
      if (disabledIds.has(im.clip_id) || !visibleTrackIds.has(im.track_id)) continue;
      if (soloTrackIds.size > 0 && !soloTrackIds.has(im.track_id)) continue;
      if (isActiveAtPlayhead(t, im.start_us, im.duration_us)) {
        const asset = comp.assets.find((a) => a.asset_id === im.asset_id);
        if (asset?.path) {
          layers.push({
            kind: 'image',
            clipId: im.clip_id,
            trackId: im.track_id,
            trackIndex: trackIndexMap.get(im.track_id) ?? 0,
            path: asset.path,
            startUs: im.start_us,
            durationUs: im.duration_us,
            sourceInUs: 0,
          });
        }
      }
    }
    return layers.sort((a, b) => b.trackIndex - a.trackIndex);
  });

  const primaryVisual = $derived(activeVisualLayers[activeVisualLayers.length - 1] ?? null);

  const activeGraphics = $derived.by(() => {
    if (!comp) return [];
    const t = studio.playheadUs;
    return comp.graphic_clips
      .filter((g) => {
        if (disabledIds.has(g.clip_id) || !visibleTrackIds.has(g.track_id)) return false;
        if (soloTrackIds.size > 0 && !soloTrackIds.has(g.track_id)) return false;
        if (!isActiveAtPlayhead(t, g.start_us, g.duration_us)) return false;
        return studio.evaluateProperty(g.clip_id, 'Opacity', Math.max(0, t - g.start_us)) > 0.005;
      })
      .sort((a, b) => (trackIndexMap.get(b.track_id) ?? 0) - (trackIndexMap.get(a.track_id) ?? 0));
  });

  const activeTexts = $derived.by(() => {
    if (!comp) return [];
    const t = studio.playheadUs;
    return comp.text_clips
      .filter((tx) => {
        if (disabledIds.has(tx.clip_id) || !visibleTrackIds.has(tx.track_id)) return false;
        if (soloTrackIds.size > 0 && !soloTrackIds.has(tx.track_id)) return false;
        if (!isActiveAtPlayhead(t, tx.start_us, tx.duration_us)) return false;
        return studio.evaluateProperty(tx.clip_id, 'Opacity', Math.max(0, t - tx.start_us)) > 0.005;
      })
      .sort((a, b) => (trackIndexMap.get(b.track_id) ?? 0) - (trackIndexMap.get(a.track_id) ?? 0));
  });

  const activeQuizzes = $derived.by(() => {
    if (!comp) return [];
    const t = studio.playheadUs;
    return comp.quiz_clips.filter(
      (q) =>
        !disabledIds.has(q.clip_id) &&
        (soloTrackIds.size === 0 || soloTrackIds.has(q.track_id)) &&
        visibleTrackIds.has(q.track_id) &&
        isActiveAtPlayhead(t, q.start_us, q.duration_us),
    );
  });

  const activeBgMode = $derived.by(() => {
    if (!comp || !primaryVisual) return 'none';
    return String(comp.canvas_background_modes?.[primaryVisual.clipId] ?? 'none').toLowerCase();
  });

  const activeBgColor = $derived.by(() => {
    if (!comp || !primaryVisual) return '#0d0f14';
    return comp.canvas_background_colors?.[primaryVisual.clipId] ?? '#0d0f14';
  });

  function isVideoLayerMuted(layer: StageVisualLayer): boolean {
    return (
      studio.montageSoloMuted ||
      mutedTrackIds.has(layer.trackId) ||
      mutedSourceIds.has(layer.clipId) ||
      Boolean(comp?.clip_visual_variations?.[layer.clipId]?.mute_source_audio)
    );
  }

  function layerTransformStyle(layer: StageVisualLayer): string {
    const localUs = Math.max(0, studio.playheadUs - layer.startUs);
    const eff = evaluateEffectiveClipTransform(comp, layer.clipId, localUs, studio.playheadUs, (id, prop, t) =>
      studio.evaluateProperty(id, prop === 'Rotation' ? 'RotationDegrees' : prop, t)
    );
    const cam = liveCamera25d?.enabled ? applyCamera25dTransform(eff, layer.trackId, liveCamera25d) : eff;
    const sx = resolveDraftNumber(liveTransformDraft, layer.clipId, 'scaleX', cam.scaleX);
    const sy = resolveDraftNumber(liveTransformDraft, layer.clipId, 'scaleY', cam.scaleY);
    const px = resolveDraftNumber(liveTransformDraft, layer.clipId, 'posX', cam.posX) * stageScale;
    const py = resolveDraftNumber(liveTransformDraft, layer.clipId, 'posY', cam.posY) * stageScale;
    const rot = resolveDraftNumber(liveTransformDraft, layer.clipId, 'rotationDeg', cam.rotationDeg);
    const op = eff.opacity;
    const vars = comp?.clip_visual_variations?.[layer.clipId];
    const flipX = vars?.flip_horizontal ? -1 : 1;
    const cropScale = vars?.reframe_crop ? 1.04 : 1.0;
    const slowZoom = computeSlowZoomScale(comp, layer.clipId, localUs, layer.durationUs);
    const fx = computeClipEffectsStyle(comp, layer.clipId);
    const effectiveMask =
      liveMaskOverride?.clipId === layer.clipId
        ? liveMaskOverride.mask
        : comp?.clip_masks?.[layer.clipId];
    const maskParts = computeClipMaskCssParts(effectiveMask);
    const mergedFilter = [fx.filter !== 'none' ? fx.filter : '', maskParts.extraFilter ?? '']
      .filter(Boolean)
      .join(' ');
    const z = trackZIndex(layer.trackId);
    const fxSx = sx * flipX * cropScale * slowZoom;
    const fxSy = sy * cropScale * slowZoom;
    const hasTx =
      Math.abs(px) > 0.01 ||
      Math.abs(py) > 0.01 ||
      Math.abs(rot) > 0.01 ||
      Math.abs(fxSx - 1) > 0.001 ||
      Math.abs(fxSy - 1) > 0.001;
    const txCss = hasTx ? ` transform: translate(${px}px, ${py}px) rotate(${rot}deg) scale(${fxSx}, ${fxSy});` : '';
    const opCss = op < 0.999 ? ` opacity: ${op};` : '';
    return applyStageVisualEvaluation(comp, layer.clipId, z, studio.playheadUs, stageScale, `z-index:${z};${txCss}${opCss}${mergedFilter ? ` filter: ${mergedFilter};` : ''}${fx.mixBlendMode !== 'normal' ? ` mix-blend-mode: ${fx.mixBlendMode};` : ''}${maskParts.css}`);
  }

  function overlayKeyframeStyle(clipId: string, startUs: number, trackId: string): string {
    const localUs = Math.max(0, studio.playheadUs - startUs);
    const eff = evaluateEffectiveClipTransform(comp, clipId, localUs, studio.playheadUs, (id, prop, t) =>
      studio.evaluateProperty(id, prop === 'Rotation' ? 'RotationDegrees' : prop, t)
    );
    const cam = liveCamera25d?.enabled ? applyCamera25dTransform(eff, trackId, liveCamera25d) : eff;
    const sx = resolveDraftNumber(liveTransformDraft, clipId, 'scaleX', cam.scaleX);
    const sy = resolveDraftNumber(liveTransformDraft, clipId, 'scaleY', cam.scaleY);
    const px = resolveDraftNumber(liveTransformDraft, clipId, 'posX', cam.posX) * stageScale;
    const py = resolveDraftNumber(liveTransformDraft, clipId, 'posY', cam.posY) * stageScale;
    const rot = resolveDraftNumber(liveTransformDraft, clipId, 'rotationDeg', cam.rotationDeg);
    const op = eff.opacity;
    const fx = computeClipEffectsStyle(comp, clipId);
    const effectiveMask =
      liveMaskOverride?.clipId === clipId
        ? liveMaskOverride.mask
        : comp?.clip_masks?.[clipId];
    const maskParts = computeClipMaskCssParts(effectiveMask);
    const mergedFilter = [fx.filter !== 'none' ? fx.filter : '', maskParts.extraFilter ?? '']
      .filter(Boolean)
      .join(' ');
    const z = trackZIndex(trackId);
    return applyStageOverlayEvaluation(comp, clipId, z, studio.playheadUs, stageScale, `z-index:${z}; opacity:${op}; transform: translate(calc(-50% + ${px}px), calc(-50% + ${py}px)) rotate(${rot}deg) scale(${sx}, ${sy});${mergedFilter ? ` filter: ${mergedFilter};` : ''}${fx.mixBlendMode !== 'normal' ? ` mix-blend-mode: ${fx.mixBlendMode};` : ''}${maskParts.css}`);
  }

  const textTreatmentMap = $derived.by(() => {
    const map = new Map<string, TextTreatmentEntry>();
    for (const entry of comp?.text_audio?.treatments ?? []) {
      map.set(entry.clip_id, entry);
    }
    return map;
  });

  const canvasBoxes = $derived.by(() => {
    if (!comp || !interactiveCanvas) return [];
    return buildStageCanvasBoxes({
      comp,
      playheadUs: studio.playheadUs,
      stageScale,
      stageFrameEl,
      videoRefs,
      activeVisualLayers,
      activeGraphics,
      activeTexts,
      activeQuizzes,
      liveTransformDraft,
      evaluateProperty: (id, prop, t) => studio.evaluateProperty(id, prop, t),
      trackZIndex,
    });
  });

  const selectedCanvasBox = $derived(
    studio.selectedClipId ? (canvasBoxes.find((b) => b.clipId === studio.selectedClipId) ?? null) : null,
  );

  async function handleCommitTransform(draft: LiveTransformDraft) {
    if (!comp) return;
    const commitEpoch = draftEpoch;
    const box = canvasBoxes.find((b) => b.clipId === draft.clipId);
    const frame = computeClipCurrentFrame(studio.playheadUs, box?.startUs ?? 0, fps);
    const round2 = (v: number) => Math.round(v * 100) / 100;
    try {
      const patch: Record<string, unknown> = {};
      if (draft.xPercent !== undefined || draft.yPercent !== undefined) {
        patch.xPercent = round2(draft.xPercent ?? box?.xPercent ?? 50);
        patch.yPercent = round2(draft.yPercent ?? box?.yPercent ?? 50);
      }
      const kfUpdates: Array<Record<string, unknown>> = [];
      if (draft.posX !== undefined) kfUpdates.push({ property: 'PositionX', frame, value: draft.posX, interpolation: 'Linear' });
      if (draft.posY !== undefined) kfUpdates.push({ property: 'PositionY', frame, value: draft.posY, interpolation: 'Linear' });
      if (draft.scaleX !== undefined) kfUpdates.push({ property: 'ScaleX', frame, value: draft.scaleX, interpolation: 'Linear' });
      if (draft.scaleY !== undefined) kfUpdates.push({ property: 'ScaleY', frame, value: draft.scaleY, interpolation: 'Linear' });
      if (draft.rotationDeg !== undefined) kfUpdates.push({ property: 'RotationDegrees', frame, value: draft.rotationDeg, interpolation: 'Linear' });
      if (kfUpdates.length > 0) patch.setKeyframes = kfUpdates;
      if (Object.keys(patch).length > 0) {
        await studio.updateClipExtended(draft.clipId, patch);
      }
    } finally {
      if (commitEpoch === draftEpoch) setLiveDraft(null, false);
    }
  }

  async function handleCommitInlineText(clipId: string, text: string) {
    editingTextClipId = null;
    const existing = comp?.text_clips.find((t) => t.clip_id === clipId);
    if (!existing || existing.text === text) return;
    await studio.mutate('studio.composition.update_clip', { clipId, text });
  }

  const maxVignette = $derived.by(() => {
    let m = 0;
    for (const layer of activeVisualLayers) {
      const v = computeClipEffectsStyle(comp, layer.clipId).vignetteIntensity;
      if (v > m) m = v;
    }
    return m;
  });

  const anyLoading = $derived(activeVisualLayers.some((l) => loadingClips[l.clipId]));
  const firstError = $derived.by(() => {
    for (const l of activeVisualLayers) {
      if (errorClips[l.clipId]) return errorClips[l.clipId];
    }
    return '';
  });

  $effect(() => {
    const compId = comp?.composition_id;
    const activeIds = new Set(activeVisualLayers.map((l) => l.clipId));
    if (!compId) {
      loadingClips = {};
      errorClips = {};
      return;
    }
    for (const key of Object.keys(loadingClips)) {
      if (!activeIds.has(key)) delete loadingClips[key];
    }
    for (const key of Object.keys(errorClips)) {
      if (!activeIds.has(key)) delete errorClips[key];
    }
  });

  $effect(() => {
    if (isSuspendedByExpanded) return;
    audioEngine.setMasterVolume(studio.masterVolume);
    audioEngine.setMasterMuted(studio.montageSoloMuted);
    audioEngine.setMonitorMono(studio.monitorMono);
    audioEngine.setMonitorDim(studio.monitorDim);
  });

  const audioSpecs = $derived.by(() => {
    const specs = buildAudioPlaybackSpecs(comp, (p) => bridge.mediaUrl(p));
    if (!comp || soloTrackIds.size === 0) return specs;
    const allowedIds = new Set(
      comp.audio_clips.filter((c) => soloTrackIds.has(c.track_id)).map((c) => c.clip_id),
    );
    return specs.filter((s) => allowedIds.has(s.id));
  });

  $effect(() => {
    if (isSuspendedByExpanded) return;
    const playing = studio.playing;
    const specs = audioSpecs;
    const rate = studio.playbackRate;
    const seekNonce = studio.playbackSeekNonce;
    const playheadUs = untrack(() => studio.playheadUs);
    void audioEngine.sync(playheadUs, playing, specs, rate, seekNonce);
  });

  $effect(() => {
    return () => {
      if (!isSuspendedByExpanded) {
        audioEngine.stopAll();
      }
    };
  });

  $effect(() => {
    const t = studio.playheadUs;
    const isPlaying = studio.playing && !isSuspendedByExpanded;
    if (isSuspendedByExpanded) {
      for (const el of Object.values(videoRefs)) {
        if (el && !el.paused) el.pause();
      }
      if (blurVideoEl && !blurVideoEl.paused) blurVideoEl.pause();
      return;
    }
    const masterVol = Math.max(0, Math.min(1, studio.masterVolume * (studio.monitorDim ? 0.2512 : 1.0)));
    for (const layer of activeVisualLayers) {
      if (layer.kind !== 'video') continue;
      const el = videoRefs[layer.clipId];
      if (!el) continue;
      const clipRate = comp?.video_playback_rates?.[layer.clipId] ?? 1.0;
      const effRate = Math.max(0.25, Math.min(4.0, clipRate * studio.playbackRate));
      if (Math.abs(el.playbackRate - effRate) > 0.001) el.playbackRate = effRate;
      el.muted = isVideoLayerMuted(layer);
      el.volume = masterVol;

      const targetSec = Math.max(0, ((t - layer.startUs) * clipRate + layer.sourceInUs) / 1_000_000);
      const drift = Math.abs(el.currentTime - targetSec);
      const threshold = isPlaying ? 0.12 : 0.03;
      if (drift > threshold && !el.seeking && el.readyState >= 1) {
        try {
          el.currentTime = targetSec;
        } catch {
          // video metadata not loaded yet
        }
      }
      if (isPlaying && el.paused) {
        void el.play().catch(() => undefined);
      } else if (!isPlaying && !el.paused) {
        el.pause();
      }
    }

    if (blurVideoEl && primaryVisual?.kind === 'video') {
      const clipRate = comp?.video_playback_rates?.[primaryVisual.clipId] ?? 1.0;
      const effRate = Math.max(0.25, Math.min(4.0, clipRate * studio.playbackRate));
      if (Math.abs(blurVideoEl.playbackRate - effRate) > 0.001) blurVideoEl.playbackRate = effRate;
      const targetSec = Math.max(
        0,
        ((t - primaryVisual.startUs) * clipRate + primaryVisual.sourceInUs) / 1_000_000,
      );
      const drift = Math.abs(blurVideoEl.currentTime - targetSec);
      const threshold = isPlaying ? 0.12 : 0.03;
      if (drift > threshold && !blurVideoEl.seeking && blurVideoEl.readyState >= 1) {
        try {
          blurVideoEl.currentTime = targetSec;
        } catch {
          // ignore
        }
      }
      if (isPlaying && blurVideoEl.paused) {
        void blurVideoEl.play().catch(() => undefined);
      } else if (!isPlaying && !blurVideoEl.paused) {
        blurVideoEl.pause();
      }
    }
  });

  function boxStyleCss(box: TextClipBoxStyle | null | undefined, scale: number): string {
    if (!box) return '';
    const parts: string[] = [];
    if (box.background_color_hex) parts.push(`background:${box.background_color_hex};`);
    if (box.border_color_hex) {
      const bw = Math.max(1, (box.border_width_px ?? 2) * scale);
      parts.push(`border:${bw}px solid ${box.border_color_hex};`);
    }
    if (box.corner_radius_px != null) {
      parts.push(`border-radius:${Math.max(2, box.corner_radius_px * scale)}px;`);
    }
    if (box.padding_x_px != null || box.padding_y_px != null) {
      const px = Math.max(4, (box.padding_x_px ?? 12) * scale);
      const py = Math.max(2, (box.padding_y_px ?? 6) * scale);
      parts.push(`padding:${py}px ${px}px;`);
    }
    if (box.width_percent != null) parts.push(`width:${box.width_percent}%;`);
    if (box.height_percent != null) parts.push(`min-height:${box.height_percent}%;`);
    return parts.join(' ');
  }

  function bindVideoEl(node: HTMLVideoElement, clipId: string) {
    videoRefs[clipId] = node;
    return {
      destroy() {
        delete videoRefs[clipId];
      },
    };
  }

  function onStageDrop(event: DragEvent): void {
    event.preventDefault();
    const eff = event.dataTransfer?.getData('application/x-tc-effect');
    if (eff) {
      const targetClip = studio.selectedClipId ?? primaryVisual?.clipId ?? undefined;
      void studio.toggleEffectOnClip(eff, targetClip);
      return;
    }
    const preset = event.dataTransfer?.getData('application/x-tc-text-preset');
    if (preset) {
      void studio.addTextPreset(preset);
      return;
    }
    const rawMedia = event.dataTransfer?.getData('application/x-tc-media');
    if (rawMedia) {
      try {
        const parsed = JSON.parse(rawMedia) as { assetId?: string; sourcePath?: string; kind?: string };
        void studio.insertMediaAsset(parsed);
      } catch {
        // ignore
      }
    }
  }

  async function captureFramePngBase64(): Promise<string | null> {
    if (!comp || !stageFrameEl) return null;
    return captureStageFramePng({
      comp,
      stageFrameEl,
      playheadUs: studio.playheadUs,
      previewQuality: studio.previewQuality,
      activeBgMode,
      activeBgColor,
      primaryVisual,
      blurVideoEl,
      videoRefs,
      activeVisualLayers,
      activeGraphics,
      activeTexts,
      activeQuizzes,
      maxVignette,
      evaluateProperty: (id, prop, t) => studio.evaluateProperty(id, prop, t),
    });
  }

  async function handleSnapshot() {
    const dataUrl = await captureFramePngBase64();
    if (!dataUrl || !comp) return;
    const a = document.createElement('a');
    a.href = dataUrl;
    a.download = `snapshot-${comp.name || 'montage'}-${formatTimecode(studio.playheadUs, fps).replace(/[:.]/g, '-')}.png`;
    a.click();
    app.notify('success', 'Capture PNG enregistrée.');
  }

  $effect(() => {
    if (isSuspendedByExpanded) return;
    studio.registerPreviewCapture(captureFramePngBase64);
    return () => studio.registerPreviewCapture(null);
  });
</script>

{#if expandedMode}
  <div class="expanded-controls-bar">
    <button type="button" class="btn sm" onclick={() => (studio.expandedPreviewOpen = false)}>
      Retour au montage
    </button>
    <button type="button" class="btn xs" onclick={() => studio.stepFrame(-1)}>−1 image</button>
    <button type="button" class="btn xs" onclick={() => studio.stepFrame(1)}>+1 image</button>
    <input
      class="text-input mono"
      style="width:88px; height:24px;"
      type="number"
      step={Number((1 / fps).toFixed(4))}
      min="0"
      max={studio.durationUs / 1_000_000}
      value={(studio.playheadUs / 1_000_000).toFixed(3)}
      onchange={(e) => studio.seek(Number(e.currentTarget.value) * 1_000_000)}
    />
    <button type="button" class="btn xs" disabled={!comp} onclick={() => void studio.splitAtPlayhead()}>
      Couper au curseur
    </button>
    <button
      type="button"
      class="btn xs"
      disabled={studio.undoStack.length === 0}
      onclick={() => void studio.undo()}
    >
      Annuler
    </button>
  </div>
{/if}

<PreviewHeaderBar
  {compactMode}
  {expandedMode}
  {rhythmView}
  {motionWorkspaceMode}
  {stageWidthPx}
  onSnapshot={() => void handleSnapshot()}
  {overlayPrefs}
  zoom={viewportZoom}
  panActive={panToolActive}
  {hasPanOffset}
  onUpdateOverlayPrefs={updateOverlayPrefs}
  onChangeZoom={(z) => (viewportZoom = z)}
  onTogglePan={() => (panToolActive = !panToolActive)}
  onResetView={resetView}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="stage-viewport"
  class:is-pan-ready={effectivePanTool && !isPanning}
  class:is-panning={isPanning}
  onwheel={handleViewportWheel}
  onpointerdown={handleViewportPointerDown}
  ondragover={(e) => e.preventDefault()}
  ondrop={onStageDrop}
>
  {#if !comp || !compHasContent}
    <div class="stage-empty mono">
      {audioOnly ? 'Lecture audio seule' : 'Ajoute une vidéo pour démarrer l’aperçu'}
    </div>
  {:else}
    <div class="stage-zoom-surface" style={zoomSurfaceStyle}>
      <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
      <div
        bind:this={stageFrameEl}
        class="stage-frame {ratioClass}"
        class:is-interactive={interactiveCanvas}
        class:is-tool-draw={isDrawToolActive}
        class:is-wireframe={wireframeMode}
        class:alpha-checkerboard={overlayPrefs.alphaCheckerboard && activeBgMode !== 'solid_color' && activeBgMode !== 'solidcolor'}
        onpointerdown={(e) => {
          if (isDrawToolActive && onCanvasToolPointerDown && e.button === 0 && !e.altKey && stageFrameEl) {
            const rect = stageFrameEl.getBoundingClientRect();
            const xPercent = Math.max(0, Math.min(100, ((e.clientX - rect.left) / Math.max(1, rect.width)) * 100));
            const yPercent = Math.max(0, Math.min(100, ((e.clientY - rect.top) / Math.max(1, rect.height)) * 100));
            e.preventDefault();
            e.stopPropagation();
            suppressNextFrameClick = true;
            setTimeout(() => { suppressNextFrameClick = false; }, 80);
            onCanvasToolPointerDown({ xPercent, yPercent, shiftKey: e.shiftKey });
          }
        }}
        onclick={() => {
          if (effectivePanTool || suppressNextFrameClick || editingTextClipId || isDrawToolActive || isVectorOverlayActive || isMaskOverlayActive) return;
          studio.togglePlay();
        }}
        ondblclick={() => {
          if (effectivePanTool || editingTextClipId || isDrawToolActive || isVectorOverlayActive || isMaskOverlayActive) return;
          if (!expandedMode) studio.expandedPreviewOpen = true;
        }}
        style={ratioClass === 'custom'
          ? `width:min(100cqw, calc(100cqh * ${Math.max(1, comp.width)} / ${Math.max(1, comp.height)})); height:auto; aspect-ratio:${Math.max(1, comp.width)}/${Math.max(1, comp.height)}; background:${activeBgMode === 'solidcolor' || activeBgMode === 'solid_color' ? activeBgColor : ''};`
          : activeBgMode === 'solidcolor' || activeBgMode === 'solid_color'
            ? `background:${activeBgColor};`
            : ''}
      >
        <div class="stage-clip-mask">
          <MotionStageAtmosphereOverlay layer="backdrop" {comp} playheadUs={studio.playheadUs} {stageFrameEl} />
          {#if primaryVisual && activeBgMode === 'blur'}
            {#if primaryVisual.kind === 'image'}
              <img class="stage-layer-blur-bg" src={bridge.mediaUrl(primaryVisual.path)} crossorigin="anonymous" alt="" />
            {:else}
              <video
                bind:this={blurVideoEl}
                class="stage-layer-blur-bg"
                muted
                playsinline
                preload="auto"
                crossorigin="anonymous"
                src={bridge.mediaUrl(primaryVisual.path)}
                onloadedmetadata={(e) => {
                  const el = e.currentTarget;
                  const clipRate = comp?.video_playback_rates?.[primaryVisual.clipId] ?? 1.0;
                  const targetSec = Math.max(
                    0,
                    ((studio.playheadUs - primaryVisual.startUs) * clipRate + primaryVisual.sourceInUs) / 1_000_000,
                  );
                  try {
                    el.currentTime = targetSec;
                  } catch {
                    // ignore
                  }
                  if (studio.playing && !isSuspendedByExpanded) {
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
                src={bridge.mediaUrl(layer.path)}
                alt="Aperçu visuel"
                onload={() => {
                  loadingClips[layer.clipId] = false;
                  delete errorClips[layer.clipId];
                }}
                onerror={() => {
                  loadingClips[layer.clipId] = false;
                  errorClips[layer.clipId] = `Média introuvable ou illisible : ${layer.path.split(/[\\/]/).pop() ?? layer.clipId}`;
                }}
              />
            {:else}
              <video
                use:bindVideoEl={layer.clipId}
                class="stage-layer-media"
                class:cover={fitModeForClip(comp, layer.clipId) === 'cover'}
                style={layerTransformStyle(layer)}
                src={bridge.mediaUrl(layer.path)}
                preload="auto"
                crossorigin="anonymous"
                muted={isVideoLayerMuted(layer)}
                playsinline
                onloadstart={() => {
                  loadingClips[layer.clipId] = true;
                }}
                onwaiting={() => {
                  loadingClips[layer.clipId] = true;
                }}
                oncanplay={(e) => {
                  loadingClips[layer.clipId] = false;
                  delete errorClips[layer.clipId];
                  if (studio.playing && !isSuspendedByExpanded && e.currentTarget.paused) {
                    void e.currentTarget.play().catch(() => undefined);
                  }
                }}
                onloadedmetadata={(e) => {
                  const el = e.currentTarget;
                  const clipRate = comp?.video_playback_rates?.[layer.clipId] ?? 1.0;
                  const targetSec = Math.max(
                    0,
                    ((studio.playheadUs - layer.startUs) * clipRate + layer.sourceInUs) / 1_000_000,
                  );
                  try {
                    el.currentTime = targetSec;
                  } catch {
                    // ignore
                  }
                  if (studio.playing && !isSuspendedByExpanded) {
                    void el.play().catch(() => undefined);
                  }
                }}
                onerror={() => {
                  loadingClips[layer.clipId] = false;
                  errorClips[layer.clipId] = `Média introuvable ou illisible : ${layer.path.split(/[\\/]/).pop() ?? layer.clipId}`;
                }}
              ></video>
            {/if}
          {/each}

          {#if maxVignette > 0}
            <div class="stage-vignette-overlay" style="opacity:{maxVignette}"></div>
          {/if}

          {#if studio.previewQuality !== 'full'}
            <div class="stage-quality-badge mono">
              {studio.previewQuality === 'half' ? '1/2' : '1/4'}
            </div>
          {/if}

          {#if anyLoading}
            <div class="stage-loading-pill">Chargement…</div>
          {/if}

          {#if firstError}
            <div class="stage-error-banner" role="alert">{firstError}</div>
          {/if}

          {#each activeGraphics as g (g.clip_id)}
            {@const gLeft = liveTransformDraft?.clipId === g.clip_id && liveTransformDraft.xPercent !== undefined ? liveTransformDraft.xPercent : g.x_percent}
            {@const gTop = liveTransformDraft?.clipId === g.clip_id && liveTransformDraft.yPercent !== undefined ? liveTransformDraft.yPercent : g.y_percent}
            {@const gLocalUs = Math.max(0, studio.playheadUs - g.start_us)}
            {@const gProg = g.duration_us > 0 ? Math.min(1, gLocalUs / g.duration_us) : 0}
            {@const gIntro = Math.min(1, gLocalUs / Math.min(500_000, Math.max(1, g.duration_us * 0.35)))}
            {@const activeRig = liveVectorRigOverride?.clipId === g.clip_id ? liveVectorRigOverride.rig : g.box_style?.vector_rig}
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
            {@const txLeft = liveTransformDraft?.clipId === tx.clip_id && liveTransformDraft.xPercent !== undefined ? liveTransformDraft.xPercent : tx.x_percent}
            {@const txTop = liveTransformDraft?.clipId === tx.clip_id && liveTransformDraft.yPercent !== undefined ? liveTransformDraft.yPercent : tx.y_percent}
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

          <MotionStageAtmosphereOverlay layer="lights" {comp} playheadUs={studio.playheadUs} {stageFrameEl} />
          <PreviewGuidesOverlay
            prefs={overlayPrefs}
            compWidth={comp.width}
            compHeight={comp.height}
            {snapGuides}
          />
        </div>

        {#if wireframeMode && interactiveCanvas}
          <div class="stage-wireframe-layer">
            {#each canvasBoxes as box (box.clipId)}
              {@const clipLabel = studio.allClips.find((c) => c.clipId === box.clipId)?.label ?? box.kind}
              <button
                type="button"
                class="stage-wireframe-box"
                style="left:{(box.centerX / Math.max(1, comp.width)) * 100}%; top:{(box.centerY / Math.max(1, comp.height)) * 100}%; width:{(box.width / Math.max(1, comp.width)) * 100}%; height:{(box.height / Math.max(1, comp.height)) * 100}%; transform: translate(-50%, -50%) rotate({box.rotationDeg}deg);"
                onclick={(e) => {
                  e.stopPropagation();
                  studio.selectClip(box.clipId);
                }}
              >
                <span class="stage-wireframe-tag">{clipLabel}</span>
              </button>
            {/each}
          </div>
        {/if}

        {#if isVectorOverlayActive && comp}
          <MotionVectorCanvasOverlay {comp} {stageFrameEl} activeTool={activeCanvasTool} />
        {/if}
        {#if motionWorkspaceMode && interactiveCanvas && showMotionPath && (studio.selectedClipId || motionWorkspace.selectedGroupId) && !isVectorOverlayActive && !isMaskOverlayActive && comp}
          <MotionPathOverlay {comp} {stageFrameEl} clipId={motionWorkspace.selectedGroupId ?? studio.selectedClipId!} />
        {/if}
        {#if isMaskOverlayActive && comp}
          <MotionMaskOverlay {comp} {stageFrameEl} selectedBox={selectedCanvasBox} />
        {/if}

        {#if interactiveCanvas && !effectivePanTool && !isDrawToolActive && !isVectorOverlayActive && !isMaskOverlayActive}
          <PreviewTransformOverlay
            {comp}
            {stageFrameEl}
            {stageScale}
            boxes={canvasBoxes}
            selectedBox={selectedCanvasBox}
            {editingTextClipId}
            snapGuidesEnabled={overlayPrefs.snapGuidesEnabled}
            {expandedMode}
            onDraftChange={(d) => setLiveDraft(d, true)}
            onSnapGuidesChange={(g) => (snapGuides = g)}
            onCommitTransform={handleCommitTransform}
            onStartInlineTextEdit={(id) => (editingTextClipId = id)}
            onCommitInlineText={handleCommitInlineText}
            onCancelInlineText={() => (editingTextClipId = null)}
          />
        {/if}

        {#if motionWorkspaceMode && interactiveCanvas && motionWorkspace.workspaceMode === 'stage'}
          <MotionStageAtmosphereOverlay
            layer="handles"
            {comp}
            playheadUs={studio.playheadUs}
            {stageFrameEl}
            interactiveStageLights={true}
          />
        {/if}
      </div>
    </div>

    {#if viewportZoom !== 'fit' || hasPanOffset}
      <button type="button" class="stage-view-reset-pill mono" onclick={resetView}>
        {formatZoomLabel(viewportZoom)} · Réinitialiser
      </button>
    {/if}
  {/if}
</div>

{#if expandedMode}
  <ExpandedPreviewScrubber {fps} />
{/if}
<PreviewTransportBar {expandedMode} {expandedTimeline} {compactMode} {fps} />
