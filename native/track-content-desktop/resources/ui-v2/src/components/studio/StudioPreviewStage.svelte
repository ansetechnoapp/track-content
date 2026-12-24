<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import { audioEngine } from '../../lib/audioEngine';
  import { bridge } from '../../lib/ipc';
  import { app } from '../../lib/state.svelte';
  import { formatTimecode, studio, type TextTreatmentEntry } from '../../lib/studio.svelte';
  import AsyncView from '../AsyncView.svelte';
  import MotionStageAtmosphereOverlay from './motion-workspace/MotionStageAtmosphereOverlay.svelte';
  import PreviewHeaderBar from './preview/PreviewHeaderBar.svelte';
  import PreviewCanvasLayers from './preview/PreviewCanvasLayers.svelte';
  import PreviewExpandedBar from './preview/PreviewExpandedBar.svelte';
  import PreviewMotionCraftLiveLayer from './preview/PreviewMotionCraftLiveLayer.svelte';
  import { isMotionCraftHaystack, motionCraftLive } from '../../lib/studio/motionCraftLive.svelte';
  import PreviewTransformOverlay from './preview/PreviewTransformOverlay.svelte';
  import PreviewPickingHud from './preview/PreviewPickingHud.svelte';
  import PreviewFloatingContextBar from './preview/PreviewFloatingContextBar.svelte';
  import { captureDesktopPreviewPng } from './preview/previewDesktopSnapshot';
  import type { LiveCamera25dPreview } from './motion-workspace/motionSuperpowersHelpers';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import type { CompositionClipMask, VectorRigSpec } from '../../lib/types';
  import PreviewTransportBar from './preview/PreviewTransportBar.svelte';
  import { buildAudioPlaybackSpecs, computeClipEffectsStyle } from './preview/previewHelpers';
  import {
    computeOverlayLayerStyle,
    computeVisualLayerStyle,
    isVideoLayerMuted as isVideoLayerMutedHelper,
    syncPreviewVideoElements,
  } from './preview/previewMediaSync';
  import { previewLive } from './preview/previewLiveState.svelte';
  import {
    buildStageCanvasBoxes,
    captureStageFramePng,
    isActiveAtPlayhead,
    type StageVisualLayer,
  } from './preview/previewStageModel';
  import {
    computeClipCurrentFrame,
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

  const loadMotionVectorCanvasOverlay = () => import('./motion-workspace/MotionVectorCanvasOverlay.svelte');
  const loadMotionMaskOverlay = () => import('./motion-workspace/MotionMaskOverlay.svelte');
  const loadMotionPathOverlay = () => import('./motion-workspace/MotionPathOverlay.svelte');
  const loadExpandedPreviewScrubber = () => import('./preview/ExpandedPreviewScrubber.svelte');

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
  let activeDragMode = $state<'move' | 'resize' | 'rotate' | null>(null);
  let pickingHud = $state<ReturnType<typeof PreviewPickingHud> | null>(null);
  /** Le temps d'une photo de la fenêtre, l'aperçu cache ses poignées et ses barres. */
  let hideOverlaysForSnapshot = $state(false);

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
      // Alt : simple clic = calque suivant sous le curseur ; glisser au-delà de 3 px = déplacer la vue.
      const altPick = e.button === 0 && e.altKey && !effectivePanTool;
      isPanning = !altPick;
      const sx = e.clientX;
      const sy = e.clientY;
      const ox = panX;
      const oy = panY;
      let moved = false;
      const onMove = (me: PointerEvent) => {
        const dx = me.clientX - sx;
        const dy = me.clientY - sy;
        if (Math.hypot(dx, dy) > (altPick ? 3 : 2)) moved = true;
        if (altPick && !moved) return;
        isPanning = true;
        panX = ox + dx;
        panY = oy + dy;
      };
      const onUp = (ue: PointerEvent) => {
        isPanning = false;
        if (altPick && !moved && ue.type === 'pointerup') pickingHud?.cyclePickAtClientPoint(sx, sy);
        if (moved || effectivePanTool || altPick) {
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

  function handleStageContextMenu(e: MouseEvent): void {
    if (!interactiveCanvas || editingTextClipId || isDrawToolActive || isVectorOverlayActive || isMaskOverlayActive) return;
    e.preventDefault();
    pickingHud?.openMenuAtClientPoint(e.clientX, e.clientY);
  }

  $effect(() => {
    void studio.activeCompId;
    editingTextClipId = null;
    motionCraftLive.syncCompositionContext(studio.activeCompId || null);
    setLiveDraft(null, true);
    snapGuides = [];
  });

  $effect(() => {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId;
    const rev = comp?.revision;
    if (pid && cid) {
      void motionCraftLive.syncCompositionLiveScenes(pid, cid, rev);
    }
  });

  $effect(() => {
    const sel = studio.selectedClipId;
    if (motionCraftLive.dismissedClipId && motionCraftLive.dismissedClipId !== sel) {
      motionCraftLive.dismissedClipId = null;
    }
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

  const isLiveSceneWorkspace = $derived(motionWorkspaceMode && motionWorkspace.workspaceMode === 'live_scene');
  const isDrawToolActive = $derived(
    motionWorkspaceMode && !isLiveSceneWorkspace && activeCanvasTool === 'text',
  );
  const isVectorOverlayActive = $derived(
    motionWorkspaceMode && !isLiveSceneWorkspace && interactiveCanvas && ['shape', 'pen', 'node'].includes(activeCanvasTool),
  );
  const isMaskOverlayActive = $derived(
    motionWorkspaceMode && !isLiveSceneWorkspace && interactiveCanvas && activeCanvasTool === 'mask',
  );
  const effectivePanTool = $derived(
    panToolActive || (motionWorkspaceMode && activeCanvasTool === 'hand'),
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

  const activeLiveSceneUnderPlayhead = $derived.by(() => {
    if (!comp || isSuspendedByExpanded || wireframeMode) return null;
    if (motionWorkspaceMode && !isLiveSceneWorkspace) return null;
    if (effectivePanTool || isDrawToolActive || isVectorOverlayActive || isMaskOverlayActive) return null;

    const preferredIds: string[] = [];
    if (isLiveSceneWorkspace && motionWorkspace.activeLiveSceneClipId) {
      preferredIds.push(motionWorkspace.activeLiveSceneClipId);
    }
    if (studio.selectedClipId) preferredIds.push(studio.selectedClipId);
    if (primaryVisual?.kind === 'video') preferredIds.push(primaryVisual.clipId);
    for (const v of activeVisualLayers) {
      if (v.kind === 'video' && !preferredIds.includes(v.clipId)) preferredIds.push(v.clipId);
    }

    for (const cid of preferredIds) {
      const vclip = comp.video_clips.find((v) => v.clip_id === cid);
      if (!vclip) continue;
      if (disabledIds.has(vclip.clip_id) || !visibleTrackIds.has(vclip.track_id)) continue;
      if (!isActiveAtPlayhead(studio.playheadUs, vclip.start_us, vclip.duration_us)) continue;
      const known = motionCraftLive.isKnownLiveSceneClip(vclip.clip_id);
      if (!known) {
        const asset = comp.assets.find((a) => a.asset_id === vclip.asset_id);
        const sourcePath = (asset as { source_path?: string | null } | undefined)?.source_path ?? '';
        const refLabel = studio.allClips.find((c) => c.clipId === vclip.clip_id)?.label ?? '';
        if (!isMotionCraftHaystack(`${asset?.path ?? ''} ${sourcePath} ${asset?.name ?? ''} ${refLabel}`)) {
          continue;
        }
      }
      const trackLocked = comp.tracks.find((tr) => tr.track_id === vclip.track_id)?.locked ?? false;
      const isSelected = studio.selectedClipId === vclip.clip_id || (isLiveSceneWorkspace && motionWorkspace.activeLiveSceneClipId === vclip.clip_id);
      return {
        clipId: vclip.clip_id,
        startUs: vclip.start_us,
        durationUs: vclip.duration_us,
        zIndex: trackZIndex(vclip.track_id),
        trackLocked,
        isSelected,
      };
    }
    return null;
  });

  const activeLiveMotionCraft = $derived.by(() => {
    if (!activeLiveSceneUnderPlayhead) return null;
    if (motionCraftLive.dismissedClipId === activeLiveSceneUnderPlayhead.clipId && !isLiveSceneWorkspace) {
      return null;
    }
    return {
      ...activeLiveSceneUnderPlayhead,
      interactive:
        interactiveCanvas &&
        !studio.playing &&
        !hideOverlaysForSnapshot &&
        !activeLiveSceneUnderPlayhead.trackLocked,
    };
  });

  const sceneLayerMounted = $derived(
    !isSuspendedByExpanded &&
      !wireframeMode &&
      (activeLiveMotionCraft !== null || Object.keys(motionCraftLive.liveSceneIndex).length > 0),
  );

  /** Scène éditable sous le curseur, vue par le choix de calque et la barre flottante. */
  const livePickContext = $derived.by(() => {
    const live = activeLiveMotionCraft;
    if (!live?.interactive || motionCraftLive.clipId !== live.clipId || !motionCraftLive.hasRecipe) return null;
    return {
      clipId: live.clipId,
      zIndex: live.zIndex,
      localTimeSec: Math.max(0, (studio.playheadUs - live.startUs) / 1_000_000),
      sceneWidth: motionCraftLive.sceneWidth,
      sceneHeight: motionCraftLive.sceneHeight,
      layers: motionCraftLive.layers,
    };
  });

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
    return isVideoLayerMutedHelper(comp, layer, studio.montageSoloMuted, mutedTrackIds, mutedSourceIds);
  }

  function layerTransformStyle(layer: StageVisualLayer): string {
    return computeVisualLayerStyle({
      comp,
      layer,
      playheadUs: studio.playheadUs,
      stageScale,
      liveTransformDraft,
      liveCamera25d,
      liveMaskOverride,
      evaluateProperty: (id, prop, t) => studio.evaluateProperty(id, prop, t),
      trackZIndex,
    });
  }

  function overlayKeyframeStyle(clipId: string, startUs: number, trackId: string): string {
    return computeOverlayLayerStyle({
      comp,
      clipId,
      startUs,
      trackId,
      playheadUs: studio.playheadUs,
      stageScale,
      liveTransformDraft,
      liveCamera25d,
      liveMaskOverride,
      evaluateProperty: (id, prop, t) => studio.evaluateProperty(id, prop, t),
      trackZIndex,
    });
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
    syncPreviewVideoElements({
      comp,
      playheadUs: studio.playheadUs,
      isPlaying: studio.playing && !isSuspendedByExpanded,
      isSuspendedByExpanded,
      playbackRate: studio.playbackRate,
      masterVolume: studio.masterVolume,
      monitorDim: studio.monitorDim,
      activeVisualLayers,
      primaryVisual,
      videoRefs,
      blurVideoEl,
      isLayerMuted: isVideoLayerMuted,
    });
  });

  function handleRegisterVideoEl(clipId: string, node: HTMLVideoElement | null) {
    if (node) {
      videoRefs[clipId] = node;
    } else {
      delete videoRefs[clipId];
    }
  }

  function handleClipLoadState(clipId: string, loading: boolean, error?: string | null) {
    loadingClips[clipId] = loading;
    if (error === null) {
      delete errorClips[clipId];
    } else if (typeof error === 'string') {
      errorClips[clipId] = error;
    }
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
    if (activeLiveMotionCraft && motionCraftLive.isSceneDirty(activeLiveMotionCraft.clipId)) {
      // Le MP4 de cette scène est périmé : on photographie l'aperçu affiché, sans ses poignées.
      hideOverlaysForSnapshot = true;
      try {
        await tick();
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        return await captureDesktopPreviewPng();
      } catch (err) {
        app.notify('error', err instanceof Error ? err.message : 'Capture de l’aperçu impossible.');
        return null;
      } finally {
        hideOverlaysForSnapshot = false;
      }
    }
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
  <PreviewExpandedBar {fps} hasComp={Boolean(comp)} />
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

{#if activeLiveSceneUnderPlayhead && activeLiveSceneUnderPlayhead.isSelected && !isLiveSceneWorkspace && motionCraftLive.clipId === activeLiveSceneUnderPlayhead.clipId && motionCraftLive.hasRecipe}
  {@const mcClip = activeLiveSceneUnderPlayhead}
  {@const liveOn = motionCraftLive.dismissedClipId !== mcClip.clipId}
  <div class="mc-live-strip">
    <span class="mc-strip-info">
      {#if !liveOn}
        Mode bloc vidéo (8 poignées globales)
      {:else if motionCraftLive.selectedElementId}
        {motionCraftLive.selectedLayer?.label ?? motionCraftLive.selectedElementId} · Glisser, 8 poignées, rotation ou double-clic
      {:else}
        Scène vivante 60 fps · Cliquer un élément ou double-cliquer un texte
      {/if}
    </span>
    <div class="mc-strip-actions">
      {#if liveOn && motionCraftLive.canUndo}
        <button type="button" class="btn xs" onclick={() => motionCraftLive.undo()} title="Annuler (Ctrl+Z)">↶</button>
      {/if}
      <button
        type="button"
        class="btn xs primary"
        onclick={() => motionWorkspace.openLiveScene(mcClip.clipId)}
        title="Ouvrir la scène dans l’atelier (arbre de calques + sous-timeline voix)"
      >
        ◈ Ouvrir la scène
      </button>
      <button
        type="button"
        class="btn xs"
        onclick={() => (motionCraftLive.dismissedClipId = liveOn ? mcClip.clipId : null)}
        title={liveOn ? 'Manipuler le bloc vidéo global (8 poignées)' : 'Revenir à l’édition directe'}
      >
        {liveOn ? 'Bloc' : 'Éditer'}
      </button>
    </div>
  </div>
{/if}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="stage-viewport"
  class:is-pan-ready={effectivePanTool && !isPanning}
  class:is-panning={isPanning}
  onwheel={handleViewportWheel}
  onpointerdown={handleViewportPointerDown}
  oncontextmenu={handleStageContextMenu}
  ondragover={(e) => e.preventDefault()}
  ondrop={onStageDrop}
>
  {#if !comp || !compHasContent}
    <div class="stage-empty mono">
      {audioOnly ? 'Lecture audio seule' : 'Ajoute une vidéo pour démarrer l’aperçu'}
    </div>
  {:else}
    <div class="stage-zoom-surface" style={zoomSurfaceStyle}>
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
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
          if (effectivePanTool || suppressNextFrameClick || editingTextClipId || isDrawToolActive || isVectorOverlayActive || isMaskOverlayActive || livePickContext) return;
          studio.togglePlay();
        }}
        ondblclick={() => {
          if (effectivePanTool || editingTextClipId || isDrawToolActive || isVectorOverlayActive || isMaskOverlayActive || livePickContext) return;
          if (!expandedMode) studio.expandedPreviewOpen = true;
        }}
        style={ratioClass === 'custom'
          ? `width:min(100cqw, calc(100cqh * ${Math.max(1, comp.width)} / ${Math.max(1, comp.height)})); height:auto; aspect-ratio:${Math.max(1, comp.width)}/${Math.max(1, comp.height)}; background:${activeBgMode === 'solidcolor' || activeBgMode === 'solid_color' ? activeBgColor : ''};`
          : activeBgMode === 'solidcolor' || activeBgMode === 'solid_color'
            ? `background:${activeBgColor};`
            : ''}
      >
        <PreviewCanvasLayers
          {comp}
          playheadUs={studio.playheadUs}
          playing={studio.playing}
          {isSuspendedByExpanded}
          {stageScale}
          {stageFrameEl}
          {activeVisualLayers}
          {primaryVisual}
          {activeGraphics}
          {activeTexts}
          {activeQuizzes}
          {textTreatmentMap}
          {activeBgMode}
          {maxVignette}
          previewQuality={studio.previewQuality}
          {anyLoading}
          {firstError}
          {liveTransformDraft}
          {editingTextClipId}
          {liveVectorRigOverride}
          {overlayPrefs}
          {snapGuides}
          bind:blurVideoEl
          onRegisterVideoEl={handleRegisterVideoEl}
          onClipLoadState={handleClipLoadState}
          {layerTransformStyle}
          {overlayKeyframeStyle}
          {isVideoLayerMuted}
          sceneLayer={sceneLayerMounted ? sceneLayer : undefined}
        />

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
          <AsyncView
            loader={loadMotionVectorCanvasOverlay}
            props={{ comp, stageFrameEl, activeTool: activeCanvasTool }}
            compact
          />
        {/if}
        {#if motionWorkspaceMode && !isLiveSceneWorkspace && interactiveCanvas && showMotionPath && (studio.selectedClipId || motionWorkspace.selectedGroupId) && !isVectorOverlayActive && !isMaskOverlayActive && comp}
          <AsyncView
            loader={loadMotionPathOverlay}
            props={{ comp, stageFrameEl, clipId: motionWorkspace.selectedGroupId ?? studio.selectedClipId! }}
            compact
          />
        {/if}
        {#if isMaskOverlayActive && comp}
          <AsyncView
            loader={loadMotionMaskOverlay}
            props={{ comp, stageFrameEl, selectedBox: selectedCanvasBox }}
            compact
          />
        {/if}

        {#if interactiveCanvas && !effectivePanTool && !isDrawToolActive && !isVectorOverlayActive && !isMaskOverlayActive && !hideOverlaysForSnapshot}
          <PreviewTransformOverlay
            {comp}
            {stageFrameEl}
            {stageScale}
            boxes={canvasBoxes}
            selectedBox={livePickContext && selectedCanvasBox?.clipId === livePickContext.clipId ? null : selectedCanvasBox}
            occludedBelowZ={livePickContext?.zIndex ?? null}
            bind:activeDragMode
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
          <PreviewFloatingContextBar
            {comp}
            {stageFrameEl}
            {stageScale}
            selectedBox={selectedCanvasBox}
            live={livePickContext}
            suppressed={studio.playing || activeDragMode !== null || editingTextClipId !== null || isPanning}
            onEditText={(id) => (editingTextClipId = id)}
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
    {#if interactiveCanvas && !hideOverlaysForSnapshot}
      <PreviewPickingHud
        bind:this={pickingHud}
        {comp}
        boxes={canvasBoxes}
        live={livePickContext}
        {stageFrameEl}
        keepSelectionOnBackground={isLiveSceneWorkspace}
      />
    {/if}
  {/if}
</div>

{#snippet sceneLayer()}
  <PreviewMotionCraftLiveLayer
    clipId={activeLiveMotionCraft?.clipId ?? null}
    clipStartUs={activeLiveMotionCraft?.startUs ?? 0}
    clipDurationUs={activeLiveMotionCraft?.durationUs ?? 0}
    playheadUs={studio.playheadUs}
    playing={studio.playing}
    compWidth={comp?.width ?? 1920}
    {stageScale}
    zIndex={activeLiveMotionCraft?.zIndex ?? 1}
    interactive={activeLiveMotionCraft?.interactive ?? false}
    trackLocked={activeLiveMotionCraft?.trackLocked ?? false}
    onBackgroundClick={(x, y) => pickingHud?.pickBelowScene(x, y)}
    onAltPick={(x, y) => pickingHud?.cyclePickAtRatio(x, y)}
    onContextMenuAt={(x, y) => pickingHud?.openMenuAtRatio(x, y)}
  />
{/snippet}

{#if expandedMode}
  <AsyncView loader={loadExpandedPreviewScrubber} props={{ fps }} compact />
{/if}
<PreviewTransportBar
  {expandedMode}
  {expandedTimeline}
  {compactMode}
  {fps}
  {viewportZoom}
  {hasPanOffset}
  onResetView={resetView}
/>

<style>
  .mc-live-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 28px;
    padding: 3px 10px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--separator);
    font-size: 11px;
    overflow: hidden;
  }
  .mc-strip-info {
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .mc-strip-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }
  .mc-strip-actions :global(.btn) {
    white-space: nowrap;
  }
</style>
