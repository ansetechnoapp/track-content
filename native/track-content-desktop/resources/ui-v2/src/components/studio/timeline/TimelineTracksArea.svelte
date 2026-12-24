<script lang="ts">
  import '../../../styles/timeline-canvas-profiles.css';
  import { studioX5 } from '../../../lib/studio/studioX5.svelte';
  import { studio, type ExtendedComposition, type UnifiedClipRef } from '../../../lib/studio.svelte';
  import { createLiveSceneDoubleClick } from './liveSceneDoubleClick';
  import { computeMajorStepSec, openMenuPosition, type CtxMenuState } from './timelineHelpers';
  import { detectExternalDragKind, type ClipDragState, type ExternalDropPreview } from './timelineDrag';
  import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
  import { studioSelectionSync } from '../../../lib/studio/studioSelectionSync.svelte';
  import TimelineCanvasSurface from './TimelineCanvasSurface.svelte';
  import type { CanvasHitTarget, CanvasTimelineClip } from './timelineCanvasTypes';
  import { MONTAGE_TRACK_HEIGHT_PX, projectMontageToCanvasTracks } from './montageTimelineAdapter';

  let {
    comp, laneWidthPx, pxPerSec, fps, hiddenTrackIds, disabledSet, mutedSourceSet, linkedClipIds,
    displayedWorkArea, shareRangeDrag, externalDrop = $bindable(), clipDrag,
    previewAxisUs = $bindable(), activeSnapGuideUs, createTrackDropActive, createTrackDropArmed,
    newTrackMovingGhosts, nextTrackLabel, audioWaveforms, videoThumbs,
    lanesInnerEl = $bindable(), suppressNextClipClick = $bindable(), ctxMenu = $bindable(),
    effectiveTrackForClip, effectiveBoundsForClip, clipAssetPath, workAreaIncludesTrack,
    startLanePointerDown, handleLanesPointerMove, updateExternalDrop, onLaneDrop, onNewTrackDrop,
    startClipPointer, snapWithGuide, clientXToUs,
  }: {
    comp: ExtendedComposition;
    laneWidthPx: number;
    pxPerSec: number;
    fps: number;
    hiddenTrackIds: Set<string>;
    disabledSet: Set<string>;
    mutedSourceSet: Set<string>;
    linkedClipIds: Set<string>;
    displayedWorkArea: { inUs: number | null; outUs: number | null };
    shareRangeDrag: { startUs: number; currentUs: number } | null;
    externalDrop: ExternalDropPreview | null;
    clipDrag: ClipDragState | null;
    previewAxisUs: number | null;
    activeSnapGuideUs: number | null;
    createTrackDropActive: boolean;
    createTrackDropArmed: boolean;
    newTrackMovingGhosts: Array<{ clipId: string; startUs: number; durationUs: number; label: string }>;
    nextTrackLabel: string;
    audioWaveforms: Record<string, number[]>;
    videoThumbs: Record<string, string>;
    lanesInnerEl: HTMLElement | null;
    suppressNextClipClick: boolean;
    ctxMenu: CtxMenuState;
    effectiveTrackForClip: (clip: UnifiedClipRef) => string;
    effectiveBoundsForClip: (clip: UnifiedClipRef) => { startUs: number; durationUs: number; dragging: boolean };
    clipAssetPath: (clip: UnifiedClipRef) => string | null;
    workAreaIncludesTrack: (trackId: string) => boolean;
    startLanePointerDown: (event: PointerEvent) => void;
    handleLanesPointerMove: (event: PointerEvent) => void;
    updateExternalDrop: (event: DragEvent, trackId: string | null, belowLast: boolean, hoverClipId: string | null) => void;
    onLaneDrop: (event: DragEvent, trackId: string) => void | Promise<void>;
    onNewTrackDrop: (event: DragEvent) => Promise<void>;
    startClipPointer: (event: PointerEvent, clip: UnifiedClipRef, mode: 'move' | 'trim-left' | 'trim-right') => void;
    snapWithGuide: (rawUs: number, bypassSnap: boolean, ignoreIds?: Set<string>) => { us: number; snapped: boolean; guideUs: number | null };
    clientXToUs: (clientX: number, containerEl: HTMLElement) => number;
  } = $props();

  let scrollLeftPx = $state(0);
  let scrollTopPx = $state(0);
  let viewportW = $state(760);
  let viewportH = $state(240);
  const liveSceneDoubleClick = createLiveSceneDoubleClick();

  const showInsertIndicator = $derived(Boolean(clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex !== null));
  const insertTargetIndex = $derived(clipDrag?.insertTrackAtIndex ?? -1);
  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, pxPerSec)));
  const visibleTracks = $derived(comp.tracks.filter((t) => !hiddenTrackIds.has(t.track_id)));
  const totalCanvasH = $derived(Math.max(MONTAGE_TRACK_HEIGHT_PX, visibleTracks.length * MONTAGE_TRACK_HEIGHT_PX));

  const canvasTracks = $derived(
    projectMontageToCanvasTracks({
      comp, allClips: studio.allClips, hiddenTrackIds, selectedClipIds: studio.selectedClipIds,
      disabledSet, mutedSourceSet, linkedClipIds, fps, audioWaveforms, videoThumbs,
      displayedWorkArea, shareSelectionEnabled: studio.shareSelectionEnabled, shareRangeDrag,
      shareTargets: studio.shareTargets, workAreaIncludesTrack, effectiveTrackForClip,
      effectiveBoundsForClip, clipAssetPath,
    }),
  );

  $effect(() => {
    const inner = lanesInnerEl;
    if (!inner) return;
    const scrollEl = inner.closest('.tl-tracks-scroll') as HTMLElement | null;
    if (!scrollEl) return;
    const syncMetrics = (): void => {
      const headEl = scrollEl.querySelector('.tl-headers') as HTMLElement | null;
      const headW = headEl?.offsetWidth ?? 172;
      viewportW = Math.max(240, scrollEl.clientWidth - headW);
      viewportH = Math.max(100, scrollEl.clientHeight);
      scrollLeftPx = scrollEl.scrollLeft;
      scrollTopPx = scrollEl.scrollTop;
      timelineViewport.setViewportWidth(scrollEl.clientWidth);
      timelineViewport.setScrollLeft(scrollEl.scrollLeft);
    };
    syncMetrics();
    const ro = new ResizeObserver(syncMetrics);
    ro.observe(scrollEl);
    scrollEl.addEventListener('scroll', syncMetrics, { passive: true });
    return () => { ro.disconnect(); scrollEl.removeEventListener('scroll', syncMetrics); };
  });

  function onCanvasSelect(target: CanvasHitTarget | null, event: PointerEvent): void {
    if (!target || target.kind === 'empty_track') {
      liveSceneDoubleClick.reset();
      if (studio.shareSelectionEnabled && lanesInnerEl) { startLanePointerDown(event); return; }
      if (target) studio.seek(target.timeUs);
      studio.selectClip(null);
      return;
    }
    if (!target.clipId) return;
    const clip = studio.allClips.find((c) => c.clipId === target.clipId);
    if (!clip) return;
    if (target.kind === 'keyframe') { studio.selectClip(clip.clipId, false); studio.seek(target.timeUs); return; }
    if (studio.toolMode === 'split' && lanesInnerEl) {
      const clickedUs = snapWithGuide(clientXToUs(event.clientX, lanesInnerEl), event.ctrlKey).us;
      void studio.splitClipAtTime(clip.clipId, clickedUs);
      return;
    }
    if (studio.linkPendingClipId && studio.linkPendingClipId !== clip.clipId) {
      const pending = studio.linkPendingClipId;
      studio.linkPendingClipId = null;
      studio.setSelection([pending, clip.clipId]);
      void studio.toggleLinkSelection(clip.clipId);
      return;
    }
    if (studio.shareSelectionEnabled) { studio.toggleShareClip(clip.clipId); return; }
    if (suppressNextClipClick) { suppressNextClipClick = false; return; }

    if (liveSceneDoubleClick.handle(comp, clip, target.kind)) return;

    const mode = target.kind === 'trim_left' ? 'trim-left' : target.kind === 'trim_right' ? 'trim-right' : 'move';
    startClipPointer(event, clip, mode);
  }

  function onCanvasLasso(selected: CanvasTimelineClip[]): void {
    studio.setSelection(selected.map((c) => c.id));
  }

  function onCanvasContextMenu(target: CanvasHitTarget | null, event: MouseEvent): void {
    if (!target?.clipId) return;
    const clip = studio.allClips.find((c) => c.clipId === target.clipId);
    if (!clip) return;
    if (!studio.selectedClipIds.includes(clip.clipId)) studio.selectClip(clip.clipId, false);
    const timeUs = lanesInnerEl ? clientXToUs(event.clientX, lanesInnerEl) : clip.startUs;
    const pos = openMenuPosition(event.clientX, event.clientY);
    ctxMenu = { kind: 'clip', x: pos.left, y: pos.top, clip, timeUs };
  }

  function onCanvasDragOver(target: CanvasHitTarget | null, event: DragEvent): void {
    const kind = detectExternalDragKind(event.dataTransfer);
    const trackId = target?.trackId ?? visibleTracks[0]?.track_id ?? null;
    updateExternalDrop(event, trackId, false, kind === 'effect' ? (target?.clipId ?? null) : null);
  }

  function onCanvasDrop(target: CanvasHitTarget | null, event: DragEvent): void {
    const eff = event.dataTransfer?.getData('application/x-tc-effect');
    const trSlug = event.dataTransfer?.getData('application/x-tc-transition');
    const lutSlug = event.dataTransfer?.getData('application/x-tc-grade');
    if ((eff || trSlug || lutSlug) && target?.clipId) {
      event.preventDefault();
      externalDrop = null;
      if (eff) void studio.toggleEffectOnClip(eff, target.clipId);
      else if (trSlug) void studioX5.setTransition(trSlug, undefined, target.clipId);
      else if (lutSlug) void studioX5.applyGrade({ lut_preset: lutSlug, intensity: 1 }, target.clipId);
      return;
    }
    const trackId = target?.trackId ?? visibleTracks[0]?.track_id;
    if (trackId) void onLaneDrop(event, trackId);
  }
</script>

<div class="tl-lanes-wrap" class:split-mode={studio.toolMode === 'split'} class:is-clip-dragging={Boolean(clipDrag?.moved)}>
  <div bind:this={lanesInnerEl} style="width:{laneWidthPx}px; position:relative; min-height:{totalCanvasH}px;">
    <div style="position:absolute; inset:0; pointer-events:none;" aria-hidden="true">
      {#each comp.tracks as track, tIdx (track.track_id)}
        {#if showInsertIndicator && insertTargetIndex === tIdx}
          <div class="tl-insert-indicator"><span class="tl-insert-indicator-pill">+ Nouvelle piste ici · {nextTrackLabel}</span></div>
        {/if}
        {#if !hiddenTrackIds.has(track.track_id)}
          <div class="tl-lane" data-track-id={track.track_id} data-track-index={tIdx} style="height:{MONTAGE_TRACK_HEIGHT_PX}px;"></div>
        {/if}
      {/each}
    </div>

    <div class="tl-canvas-host" style="left:var(--tl-head-w, 172px); width:{viewportW}px; height:{Math.min(viewportH, Math.max(totalCanvasH, viewportH))}px;">
      <TimelineCanvasSurface
        tracks={canvasTracks} pixelsPerSecond={pxPerSec} {scrollLeftPx} {scrollTopPx}
        playheadUs={studio.playheadUs} gridStepSeconds={majorStepSec}
        snapLineUs={activeSnapGuideUs} {previewAxisUs} splitMode={studio.toolMode === 'split'}
        onSelect={onCanvasSelect} onLassoSelect={onCanvasLasso}
        onContextMenu={onCanvasContextMenu}
        hoveredClipId={studioSelectionSync.hovered?.clipId ?? null} revealHalo={studioSelectionSync.revealHalo}
        onPointerHover={(target, ev) => { studioSelectionSync.hoverFromTimeline(target?.clipId ?? null); handleLanesPointerMove(ev); }}
        onPointerLeave={() => { previewAxisUs = null; studioSelectionSync.hoverFromTimeline(null); }}
        onDragCancel={() => studio.setTimelineDragActive(false)}
        onDragOverMedia={onCanvasDragOver} onDropMedia={onCanvasDrop}
      />
    </div>

    {#if studio.allClips.length === 0 && visibleTracks.length > 0}
      <span class="tl-lane-empty-hint" style="position:absolute; top:10px; left:12px; pointer-events:none;">Glisser un média ou un texte ici pour commencer</span>
    {/if}

    {#if createTrackDropActive}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="tl-lane-drop" class:armed={createTrackDropArmed} ondragover={(e) => updateExternalDrop(e, null, true, null)} ondrop={(e) => void onNewTrackDrop(e)}>
        {#if externalDrop?.belowLast && externalDrop.kind !== 'effect'}
          <div class="tl-drop-ghost" style="left:{(externalDrop.startUs / 1_000_000) * pxPerSec}px; width:{Math.max(42, (externalDrop.durationUs / 1_000_000) * pxPerSec)}px;"><span>{externalDrop.label}</span></div>
        {:else if createTrackDropArmed && newTrackMovingGhosts.length > 0}
          <div class="tl-drop-ghost" style="left:{(newTrackMovingGhosts[0].startUs / 1_000_000) * pxPerSec}px; width:{Math.max(42, (newTrackMovingGhosts[0].durationUs / 1_000_000) * pxPerSec)}px;"><span>{newTrackMovingGhosts[0].label}{newTrackMovingGhosts.length > 1 ? ` (+${newTrackMovingGhosts.length - 1})` : ''}</span></div>
        {:else}
          <span class="tl-lane-drop-label">+ Glisser ici pour créer « {nextTrackLabel} »</span>
        {/if}
      </div>
    {/if}
  </div>
</div>
