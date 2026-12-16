<script lang="ts">
  import { flushSync } from 'svelte';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import {
    timelineViewport,
    TIMELINE_MIN_PX_PER_SEC,
    TIMELINE_MAX_PX_PER_SEC,
  } from '../../lib/studio/timelineViewport.svelte';
  import TimelineChronologiesBar from './timeline/TimelineChronologiesBar.svelte';
  import TimelineContextMenu from './timeline/TimelineContextMenu.svelte';
  import TimelineModals from './timeline/TimelineModals.svelte';
  import TimelineRuler from './timeline/TimelineRuler.svelte';
  import TimelineShareBar from './timeline/TimelineShareBar.svelte';
  import TimelineToolbar from './timeline/TimelineToolbar.svelte';
  import TimelineTrackHeaders from './timeline/TimelineTrackHeaders.svelte';
  import TimelineTracksArea from './timeline/TimelineTracksArea.svelte';
  import TimelineWorkAreaBar from './timeline/TimelineWorkAreaBar.svelte';
  import {
    MAX_COMPOSITION_TRACKS,
    buildRulerTicks,
    clipOverlapsRange,
    computeMajorStepSec,
    formatDeltaSeconds,
    handleTimelineLaneDrop,
    nextDefaultTrackName,
    openMenuPosition,
    persistTimelineHeight,
    readStoredTimelineHeight,
    snapTimelineUs,
    sourceLimitForClip,
    type CtxMenuState,
    type RenameModalState,
  } from './timeline/timelineHelpers';
  import {
    buildDragOrigins,
    canExternalDragCreateTrack,
    commitClipDragAction,
    computeAutoScrollDelta,
    computeSnapWithGuide,
    defaultExternalDropLabel,
    detectExternalDragKind,
    expandMovingClipIds,
    handleNewTrackDropAction,
    updateClipDragOnMove,
    type ClipDragState,
    type ExternalDragKind,
    type ExternalDropPreview,
  } from './timeline/timelineDrag';
  import { handleTimelineKeyDown } from './timeline/timelineShortcuts';
  import {
    getCachedVideoThumb,
    getCachedWaveform,
    requestAudioWaveform,
    requestVideoThumb,
  } from './timeline/timelineMediaVisuals';
  import { app } from '../../lib/state.svelte';
  import { bridge } from '../../lib/ipc';
  import { studio, type UnifiedClipRef } from '../../lib/studio.svelte';
  import {
    attachNonPassiveWheel,
    computeWheelZoomFactor,
    isZoomWheelGesture,
    normalizeWheelDelta,
  } from '../../lib/timelineWheel';

  let {
    expandedTimeline = false,
    rhythmView = false,
    motionMode = false,
    timelineHeightPx: controlledTimelineHeight,
  }: { expandedTimeline?: boolean; rhythmView?: boolean; motionMode?: boolean; timelineHeightPx?: number } = $props();

  $effect(() => {
    if (!rhythmView && studio.shareSelectionEnabled) {
      studio.shareSelectionEnabled = false;
      studio.linkPendingClipId = null;
    }
  });

  const MIN_PX_PER_SEC = TIMELINE_MIN_PX_PER_SEC;
  const MAX_PX_PER_SEC = TIMELINE_MAX_PX_PER_SEC;

  let pxPerSec = $state(timelineViewport.pxPerSec);
  let lastSyncedPxPerSec = timelineViewport.pxPerSec;
  let scrollRestored = false;

  $effect(() => {
    const shared = timelineViewport.pxPerSec;
    if (shared !== lastSyncedPxPerSec) {
      lastSyncedPxPerSec = shared;
      pxPerSec = shared;
    }
  });

  $effect(() => {
    if (pxPerSec !== lastSyncedPxPerSec) {
      const clamped = timelineViewport.setPxPerSec(pxPerSec);
      lastSyncedPxPerSec = clamped;
      if (pxPerSec !== clamped) pxPerSec = clamped;
    }
  });

  $effect(() => {
    if (tracksScrollEl && !scrollRestored) {
      scrollRestored = true;
      if (timelineViewport.scrollLeft > 0) {
        tracksScrollEl.scrollLeft = timelineViewport.scrollLeft;
        syncHorizontalScroll();
      }
    }
  });
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let tracksScrollEl = $state<HTMLElement | null>(null);
  let ctxMenu = $state<CtxMenuState>(null);
  let renameModal = $state<RenameModalState>(null);
  let selectedTrackId = $state<string | null>(null);
  let scrubbingPlayhead = $state(false);
  let quickActionsOpen = $state(false);
  let markerModalOpen = $state(false);

  let workHandleDrag = $state<'in' | 'out' | null>(null);
  let workTranslateDrag = $state<{
    startClientX: number;
    origInUs: number;
    origOutUs: number;
    previewInUs: number;
    previewOutUs: number;
  } | null>(null);
  let shareRangeDrag = $state<{ startUs: number; currentUs: number } | null>(null);
  let shareScopeOpen = $state<number | null>(null);
  let workScopeOpen = $state(false);

  let localTimelineHeightPx = $state(readStoredTimelineHeight());
  const resolvedTimelineHeightPx = $derived(controlledTimelineHeight ?? localTimelineHeightPx);
  let heightDrag = $state<{ startY: number; startHeight: number } | null>(null);
  let sectionEl = $state<HTMLElement | null>(null);
  let laneHeadersWidth = $state(172);
  const headW = $derived(timelineViewport.compactTrackHeaders ? 104 : laneHeadersWidth);
  let lanesInnerEl = $state<HTMLElement | null>(null);

  let rulerHover = $state<{ us: number; x: number; top: number; height: number } | null>(null);
  let previewAxisUs = $state<number | null>(null);
  let suppressRulerClick = $state(false);
  let suppressNextClipClick = $state(false);
  let autoScrollRaf: number | null = null;
  let lastPointerPos = { x: 0, y: 0, ctrlKey: false };
  let activeDragPointerId: number | null = null;

  let lasso = $state<{ x0: number; y0: number; x1: number; y1: number; active: boolean } | null>(null);
  let clipDrag = $state<ClipDragState | null>(null);
  let externalDrop = $state<ExternalDropPreview | null>(null);
  let activeExternalDragKind = $state<ExternalDragKind | null>(null);
  let windowDragDepth = 0;

  let audioWaveforms = $state<Record<string, number[]>>({});
  let videoThumbs = $state<Record<string, string>>({});

  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const totalSecs = $derived(Math.max(24, Math.ceil(studio.durationUs / 1_000_000) + 8));
  const laneWidthPx = $derived(Math.max(760, totalSecs * pxPerSec));
  const disabledSet = $derived(new Set(comp?.disabled_clip_ids ?? []));
  const mutedSourceSet = $derived(new Set(comp?.source_audio_muted_clip_ids ?? []));
  const lockedTrackIds = $derived(
    new Set((comp?.tracks ?? []).filter((t) => t.locked).map((t) => t.track_id)),
  );
  const linkedClipIds = $derived.by(() => {
    const out = new Set<string>();
    for (const g of comp?.linked_clip_groups ?? []) {
      for (const id of g) out.add(id);
    }
    return out;
  });

  const frameStepSec = $derived(fps > 0 ? 1 / fps : 1 / 30);
  const hiddenTrackIds = $derived.by(() => {
    const base = studio.foldedTemplateHiddenTrackIds();
    const merged = new Set(base);
    if (motionMode && motionWorkspace.hideShyTracks && motionWorkspace.shyTrackIds.length > 0) {
      for (const id of motionWorkspace.shyTrackIds) merged.add(id);
    }
    if (motionMode && motionWorkspace.isolationContext) {
      const allowed = new Set(motionWorkspace.isolationContext.trackIds);
      for (const tr of comp?.tracks ?? []) {
        if (!allowed.has(tr.track_id)) merged.add(tr.track_id);
      }
    }
    return merged;
  });
  const visibleTrackCount = $derived(
    (comp?.tracks ?? []).filter((track) => !hiddenTrackIds.has(track.track_id)).length,
  );
  const firstVisibleTrackId = $derived(
    (comp?.tracks ?? []).find((track) => !hiddenTrackIds.has(track.track_id))?.track_id ?? null,
  );
  const canCreateTrack = $derived(
    Boolean(comp) &&
      (comp?.tracks.length ?? 0) < MAX_COMPOSITION_TRACKS &&
      !studio.shareSelectionEnabled,
  );
  const createTrackDropActive = $derived(
    canCreateTrack &&
      ((clipDrag?.mode === 'move' && clipDrag.moved) ||
        canExternalDragCreateTrack(activeExternalDragKind)),
  );
  const insertingAtBottom = $derived(
    clipDrag?.mode === 'move' &&
      clipDrag.moved &&
      clipDrag.insertTrackAtIndex !== null &&
      clipDrag.insertTrackAtIndex >= (comp?.tracks.length ?? 0),
  );
  const createTrackDropArmed = $derived(
    createTrackDropActive &&
      (insertingAtBottom || (externalDrop?.belowLast ?? false)),
  );
  const nextTrackLabel = $derived(comp ? nextDefaultTrackName(comp.tracks) : 'Piste 1');
  const newTrackMovingGhosts = $derived.by(() => {
    if (
      !createTrackDropActive ||
      !clipDrag ||
      clipDrag.mode !== 'move' ||
      !clipDrag.createTrackOnDrop
    ) {
      return [];
    }
    return clipDrag.movingClipIds
      .map((id) => {
        const origin = clipDrag?.origins[id];
        const clip = studio.allClips.find((c) => c.clipId === id);
        if (!origin || !clip || origin.trackId !== clipDrag?.origTrackId) return null;
        return {
          clipId: id,
          startUs: Math.max(0, origin.startUs + clipDrag.deltaUs),
          durationUs: origin.durationUs,
          label: clip.label,
        };
      })
      .filter(
        (item): item is { clipId: string; startUs: number; durationUs: number; label: string } =>
          item !== null,
      );
  });

  function clipAssetPath(clip: UnifiedClipRef): string | null {
    if (!clip.assetId) return null;
    return comp?.assets.find((asset) => asset.asset_id === clip.assetId)?.path ?? null;
  }

  $effect(() => {
    const clips = studio.allClips;
    for (const clip of clips) {
      const path = clipAssetPath(clip);
      if (!path) continue;
      if (clip.kind === 'audio') {
        const cached = getCachedWaveform(path);
        if (cached && !audioWaveforms[path]) {
          audioWaveforms = { ...audioWaveforms, [path]: cached };
        } else if (!cached) {
          requestAudioWaveform(path, bridge.mediaUrl(path), (p, peaks) => {
            audioWaveforms = { ...audioWaveforms, [p]: peaks };
          });
        }
      } else if (clip.kind === 'video') {
        const cached = getCachedVideoThumb(path);
        if (cached && !videoThumbs[path]) {
          videoThumbs = { ...videoThumbs, [path]: cached };
        } else if (!cached) {
          requestVideoThumb(path, bridge.mediaUrl(path), (p, dataUrl) => {
            videoThumbs = { ...videoThumbs, [p]: dataUrl };
          });
        }
      }
    }
  });

  const majorStepSec = $derived(computeMajorStepSec(frameStepSec, pxPerSec));
  const minorStepSec = $derived(majorStepSec / 5);
  const rulerTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, minorStepSec));

  const displayedWorkArea = $derived.by(() =>
    workTranslateDrag
      ? {
          inUs: workTranslateDrag.previewInUs,
          outUs: workTranslateDrag.previewOutUs,
          trackIds: studio.workArea.trackIds,
        }
      : studio.workArea,
  );

  const workAreaDurationUs = $derived.by(() => {
    const { inUs, outUs } = displayedWorkArea;
    return inUs !== null && outUs !== null && outUs > inUs ? outUs - inUs : null;
  });

  const workAreaBounds = $derived.by(() => {
    const { inUs, outUs, trackIds } = displayedWorkArea;
    return inUs !== null && outUs !== null && outUs > inUs
      ? { startUs: inUs, endUs: outUs, scope: trackIds }
      : null;
  });

  const canAnimateStill = $derived.by(() =>
    workAreaBounds
      ? studio.allClips.some(
          (c) =>
            (c.kind === 'image' || c.kind === 'graphic' || c.kind === 'text') &&
            clipOverlapsRange(c, workAreaBounds.startUs, workAreaBounds.endUs, workAreaBounds.scope),
        )
      : false,
  );

  const canFindBroll = $derived.by(() =>
    workAreaBounds
      ? studio.allClips.some(
          (c) =>
            c.kind === 'video' &&
            clipOverlapsRange(c, workAreaBounds.startUs, workAreaBounds.endUs, workAreaBounds.scope),
        )
      : false,
  );

  const canCutAudio = $derived.by(() =>
    workAreaBounds
      ? studio.allClips.some(
          (c) =>
            c.kind === 'audio' &&
            clipOverlapsRange(c, workAreaBounds.startUs, workAreaBounds.endUs, workAreaBounds.scope),
        )
      : false,
  );

  const canSubrender = $derived(
    workAreaDurationUs !== null && workAreaDurationUs >= 1_000_000 && workAreaDurationUs <= 30_000_000,
  );

  const workAreaScopeLabel = $derived.by(() => {
    const ids = studio.workArea.trackIds;
    if (!ids) return 'Toutes les pistes';
    if (ids.length === 1) return comp?.tracks.find((t) => t.track_id === ids[0])?.name ?? '1 piste';
    return `${ids.length} pistes`;
  });

  const activeSnapGuideUs = $derived(clipDrag?.snapGuideUs ?? externalDrop?.snapGuideUs ?? null);
  const workAreaFrameCount = $derived(
    workAreaDurationUs === null ? null : Math.max(1, Math.round((workAreaDurationUs / 1_000_000) * fps)),
  );

  function workAreaIncludesTrack(trackId: string): boolean {
    const ids = displayedWorkArea.trackIds;
    return !ids || ids.includes(trackId);
  }

  $effect(() => {
    if (!sectionEl) return;
    const observer = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width ?? 0;
      laneHeadersWidth = width >= 1180 ? 220 : 172;
    });
    observer.observe(sectionEl);
    return () => observer.disconnect();
  });

  function syncHorizontalScroll(): void {
    if (rulerViewportEl && tracksScrollEl) {
      rulerViewportEl.scrollLeft = tracksScrollEl.scrollLeft;
    }
    if (tracksScrollEl) {
      timelineViewport.setScrollLeft(tracksScrollEl.scrollLeft);
    }
  }

  function clientXToUs(clientX: number, containerEl: HTMLElement): number {
    const rect = containerEl.getBoundingClientRect();
    return Math.max(0, Math.round((Math.max(0, clientX - rect.left) / pxPerSec) * 1_000_000));
  }

  function seekFromPointer(event: MouseEvent): void {
    if (clipDrag?.moved || shareRangeDrag || lasso?.active) return;
    studio.seek(clientXToUs(event.clientX, event.currentTarget as HTMLElement));
  }

  function fitZoom(): void {
    const vw = Math.max(240, (tracksScrollEl?.clientWidth ?? 900) - headW);
    const durSec = Math.max(8, studio.durationUs / 1_000_000 + 2);
    pxPerSec = Math.max(MIN_PX_PER_SEC, Math.min(MAX_PX_PER_SEC, (vw - 24) / durSec));
    if (tracksScrollEl) tracksScrollEl.scrollLeft = 0;
    syncHorizontalScroll();
  }

  function recenterOnPlayhead(): void {
    const wrap = tracksScrollEl;
    if (!wrap) return;
    const lanesVw = Math.max(200, wrap.clientWidth - headW);
    wrap.scrollLeft = Math.max(0, (studio.playheadUs / 1_000_000) * pxPerSec - lanesVw / 2);
    syncHorizontalScroll();
  }

  function zoomAtPlayhead(factor: number): void {
    const wrap = tracksScrollEl;
    const previous = pxPerSec;
    const next = Math.max(MIN_PX_PER_SEC, Math.min(MAX_PX_PER_SEC, previous * factor));
    if (!wrap || next === previous) {
      pxPerSec = next;
      return;
    }
    const viewportX = (studio.playheadUs / 1_000_000) * previous - wrap.scrollLeft;
    pxPerSec = next;
    requestAnimationFrame(() => {
      wrap.scrollLeft = Math.max(0, (studio.playheadUs / 1_000_000) * next - viewportX);
      syncHorizontalScroll();
    });
  }

  function zoomAtClientX(factor: number, clientX: number): void {
    const wrap = tracksScrollEl;
    const previous = pxPerSec;
    const next = Math.max(MIN_PX_PER_SEC, Math.min(MAX_PX_PER_SEC, previous * factor));
    if (!wrap || next === previous) {
      pxPerSec = next;
      return;
    }
    const wrapRect = wrap.getBoundingClientRect();
    const lanesViewportWidth = Math.max(1, wrap.clientWidth - headW);
    const pointerX = Math.max(
      0,
      Math.min(lanesViewportWidth, clientX - (wrapRect.left + headW)),
    );
    const anchorSec = (wrap.scrollLeft + pointerX) / previous;
    flushSync(() => {
      pxPerSec = next;
    });
    wrap.scrollLeft = Math.max(0, anchorSec * next - pointerX);
    syncHorizontalScroll();
  }

  function handleTimelineWheel(event: WheelEvent): void {
    const wrap = tracksScrollEl;
    if (!wrap) return;
    if (isZoomWheelGesture(event)) {
      event.preventDefault();
      const factor = computeWheelZoomFactor(event);
      if (factor !== 1) zoomAtClientX(factor, event.clientX);
    } else if (
      event.altKey ||
      (wrap.scrollHeight <= wrap.clientHeight && Math.abs(event.deltaY) > Math.abs(event.deltaX))
    ) {
      event.preventDefault();
      const delta = normalizeWheelDelta(event);
      wrap.scrollLeft = Math.max(0, wrap.scrollLeft + delta);
      syncHorizontalScroll();
    }
  }

  $effect(() => attachNonPassiveWheel(sectionEl, handleTimelineWheel));

  function alignUsToFrame(rawUs: number): number {
    const num = comp && comp.fps_num > 0 ? comp.fps_num : 30;
    const den = comp && comp.fps_den > 0 ? comp.fps_den : 1;
    const frameUs = (1_000_000 * den) / num;
    const clamped = Math.max(0, Math.min(studio.durationUs, rawUs));
    const frame = Math.round(clamped / frameUs);
    return Math.max(0, Math.min(studio.durationUs, Math.round(frame * frameUs)));
  }

  function setWorkAreaIn(): void {
    const inUs = alignUsToFrame(studio.playheadUs);
    const out = studio.workArea.outUs;
    studio.workArea = { inUs, outUs: out !== null && out > inUs ? out : null, trackIds: studio.workArea.trackIds };
  }

  function setWorkAreaOut(): void {
    const outUs = alignUsToFrame(studio.playheadUs);
    const inVal = studio.workArea.inUs;
    studio.workArea = { inUs: inVal !== null && inVal < outUs ? inVal : null, outUs, trackIds: studio.workArea.trackIds };
  }

  function markWorkAreaOnSelectedClip(): void {
    const clip =
      studio.selectedClip ??
      studio.allClips.find(
        (c) => studio.playheadUs >= c.startUs && studio.playheadUs < c.startUs + c.durationUs,
      ) ??
      null;
    if (!clip) return;
    const inUs = alignUsToFrame(clip.startUs);
    const outUs = alignUsToFrame(clip.startUs + clip.durationUs);
    if (outUs <= inUs) return;
    studio.workArea = { inUs, outUs, trackIds: studio.workArea.trackIds };
  }

  function clearWorkArea(): void {
    studio.workArea = { inUs: null, outUs: null, trackIds: null };
    quickActionsOpen = false;
  }

  function snapUs(rawUs: number, ignoreClipId?: string): number {
    return snapTimelineUs(rawUs, fps, studio.autoSnap, pxPerSec, studio.playheadUs, comp?.timeline_markers ?? [], studio.allClips, ignoreClipId);
  }

  function snapWithGuide(rawUs: number, bypassSnap: boolean, ignoreClipIds?: Set<string>) {
    return computeSnapWithGuide(rawUs, fps, studio.autoSnap, bypassSnap, pxPerSec, studio.playheadUs, comp?.timeline_markers ?? [], studio.allClips, ignoreClipIds);
  }

  function sourceLimitUs(clipId: string): number | null {
    return sourceLimitForClip(clipId, studio.allClips, comp?.assets ?? []);
  }

  function stopAutoScroll(): void {
    if (autoScrollRaf !== null) {
      window.cancelAnimationFrame(autoScrollRaf);
      autoScrollRaf = null;
    }
  }

  function releaseActiveDragPointer(): void {
    if (activeDragPointerId !== null) {
      try {
        tracksScrollEl?.releasePointerCapture(activeDragPointerId);
      } catch {
        // ignore if already released
      }
      activeDragPointerId = null;
    }
  }

  function buildDragMoveCtx() {
    return {
      pxPerSec,
      lanesWrapEl: tracksScrollEl,
      lanesInnerEl,
      tracksScrollEl,
      canCreateTrack,
      totalTracksCount: comp?.tracks.length ?? 0,
      lockedTrackIds,
      allClips: studio.allClips,
      snapWithGuide,
      sourceLimitUs,
    };
  }

  function applyCreateTrackCap(next: ClipDragState): ClipDragState {
    if (canCreateTrack) return next;
    return {
      ...next,
      createTrackOnDrop: false,
      insertTrackAtIndex: null,
    };
  }

  function ensureAutoScroll(): void {
    if (autoScrollRaf !== null) return;
    const step = () => {
      if (!clipDrag?.moved) {
        autoScrollRaf = null;
        return;
      }
      const { dx, dy } = computeAutoScrollDelta(
        lastPointerPos.x,
        lastPointerPos.y,
        tracksScrollEl,
        headW,
      );
      let scrolled = false;
      if (dx !== 0 && tracksScrollEl) {
        const prev = tracksScrollEl.scrollLeft;
        tracksScrollEl.scrollLeft = Math.max(0, prev + dx);
        if (tracksScrollEl.scrollLeft !== prev) {
          syncHorizontalScroll();
          scrolled = true;
        }
      }
      if (dy !== 0 && tracksScrollEl) {
        const prev = tracksScrollEl.scrollTop;
        const maxTop = Math.max(0, tracksScrollEl.scrollHeight - tracksScrollEl.clientHeight);
        tracksScrollEl.scrollTop = Math.max(0, Math.min(maxTop, prev + dy));
        if (tracksScrollEl.scrollTop !== prev) {
          scrolled = true;
        }
      }
      if (scrolled && clipDrag) {
        const { next } = updateClipDragOnMove(
          clipDrag,
          { clientX: lastPointerPos.x, clientY: lastPointerPos.y, ctrlKey: lastPointerPos.ctrlKey },
          buildDragMoveCtx(),
        );
        clipDrag = applyCreateTrackCap(next);
      }
      autoScrollRaf = window.requestAnimationFrame(step);
    };
    autoScrollRaf = window.requestAnimationFrame(step);
  }

  function cancelActiveTimelineDrags(): void {
    stopAutoScroll();
    releaseActiveDragPointer();
    clipDrag = null;
    workTranslateDrag = null;
    workHandleDrag = null;
    shareRangeDrag = null;
    scrubbingPlayhead = false;
    lasso = null;
    externalDrop = null;
    activeExternalDragKind = null;
    windowDragDepth = 0;
    studio.setTimelineDragActive(false);
  }

  function resetExternalDragState(): void {
    windowDragDepth = 0;
    activeExternalDragKind = null;
    externalDrop = null;
  }

  function updateExternalDrop(
    event: DragEvent,
    trackId: string | null,
    belowLast: boolean,
    hoverClipId: string | null = null,
  ): void {
    const kind = detectExternalDragKind(event.dataTransfer) ?? activeExternalDragKind;
    if (!kind) return;
    if (belowLast && (!canCreateTrack || !canExternalDragCreateTrack(kind))) return;
    activeExternalDragKind = kind;
    event.preventDefault();
    const isLocked = trackId ? lockedTrackIds.has(trackId) : false;
    if (event.dataTransfer) event.dataTransfer.dropEffect = isLocked && kind === 'effect' ? 'none' : 'copy';
    const meta = defaultExternalDropLabel(kind);
    const rawUs = lanesInnerEl ? clientXToUs(event.clientX, lanesInnerEl) : studio.playheadUs;
    const snap = snapWithGuide(rawUs, event.ctrlKey);
    externalDrop = {
      kind,
      trackId,
      belowLast,
      startUs: snap.us,
      durationUs: meta.durationUs,
      label: meta.label,
      hoverClipId,
      trackLocked: isLocked,
      snapGuideUs: kind === 'effect' ? null : snap.guideUs,
    };
  }

  function onLaneDrop(event: DragEvent, trackId: string): void {
    event.preventDefault();
    resetExternalDragState();
    const rawUs = lanesInnerEl
      ? clientXToUs(event.clientX, lanesInnerEl)
      : clientXToUs(event.clientX, event.currentTarget as HTMLElement);
    const dropUs = snapWithGuide(rawUs, event.ctrlKey).us;
    if (event.dataTransfer?.files && event.dataTransfer.files.length > 0) {
      void studio.importDroppedFiles(event.dataTransfer.files, {
        startUs: dropUs,
        trackId,
        insertOnTimeline: true,
      });
      return;
    }
    handleTimelineLaneDrop(event, dropUs, trackId, studio);
  }

  async function onNewTrackDrop(event: DragEvent): Promise<void> {
    event.preventDefault();
    resetExternalDragState();
    if (!canCreateTrack) return;
    const rawUs = lanesInnerEl ? clientXToUs(event.clientX, lanesInnerEl) : studio.playheadUs;
    await handleNewTrackDropAction(event, snapWithGuide(rawUs, event.ctrlKey).us, studio);
  }

  function startClipPointer(event: PointerEvent, clip: UnifiedClipRef, mode: 'move' | 'trim-left' | 'trim-right'): void {
    if (event.button !== 0 || studio.shareSelectionEnabled || lockedTrackIds.has(clip.trackId)) return;
    if (studio.toolMode === 'split' && mode === 'move') return;
    event.preventDefault();
    event.stopPropagation();

    const movingClipIds =
      mode === 'move'
        ? expandMovingClipIds(clip.clipId, studio.selectedClipIds, comp?.linked_clip_groups ?? [])
        : [clip.clipId];
    const origins = buildDragOrigins(movingClipIds, studio.allClips);
    if (Object.values(origins).some((o) => lockedTrackIds.has(o.trackId))) {
      app.notify('info', 'Une piste liée à cette sélection est verrouillée.');
      return;
    }

    lastPointerPos = { x: event.clientX, y: event.clientY, ctrlKey: event.ctrlKey };
    rulerHover = null;
    const wasAlreadySelected = studio.selectedClipIds.includes(clip.clipId);
    const isAdditive = event.ctrlKey || event.shiftKey;
    if (!isAdditive && !studio.linkPendingClipId && !wasAlreadySelected) {
      studio.selectClip(clip.clipId, false);
    }
    studio.setTimelineDragActive(true);
    clipDrag = {
      clipId: clip.clipId,
      movingClipIds,
      origins,
      mode,
      origStartUs: clip.startUs,
      origDurationUs: clip.durationUs,
      origSourceInUs: clip.sourceInUs ?? 0,
      hasSourceIn: clip.sourceInUs !== undefined,
      origTrackId: clip.trackId,
      previewTrackId: clip.trackId,
      createTrackOnDrop: false,
      movingIsAudio: clip.kind === 'audio',
      insertTrackAtIndex: null,
      willAutoStack: false,
      targetTrackIncompatible: false,
      startClientX: event.clientX,
      startClientY: event.clientY,
      startScrollLeft: tracksScrollEl?.scrollLeft ?? 0,
      deltaUs: 0,
      previewStartUs: clip.startUs,
      previewDurationUs: clip.durationUs,
      previewSourceInUs: clip.sourceInUs ?? 0,
      moved: false,
      pointerX: event.clientX,
      pointerY: event.clientY,
      collision: false,
      targetTrackLocked: false,
      snapGuideUs: null,
      pointerId: event.pointerId,
      ctrlKey: event.ctrlKey,
      shiftKey: event.shiftKey,
      wasAlreadySelected,
    };
  }

  function startLanePointerDown(event: PointerEvent): void {
    if (event.button !== 0 || studio.toolMode === 'split') return;
    const el = event.currentTarget as HTMLElement;
    if (studio.shareSelectionEnabled) {
      const startUs = snapUs(clientXToUs(event.clientX, el));
      shareRangeDrag = { startUs, currentUs: startUs };
      studio.setTimelineDragActive(true);
      return;
    }
    lasso = { x0: event.clientX, y0: event.clientY, x1: event.clientX, y1: event.clientY, active: false };
  }

  function handleLanesPointerMove(event: PointerEvent): void {
    if (!lanesInnerEl || (!studio.previewAxisEnabled && studio.toolMode !== 'split')) {
      if (previewAxisUs !== null) previewAxisUs = null;
      return;
    }
    const rawUs = clientXToUs(event.clientX, lanesInnerEl);
    const axisUs = snapWithGuide(rawUs, event.ctrlKey).us;
    previewAxisUs = axisUs;
    if (
      studio.previewAxisEnabled &&
      !studio.playing &&
      !clipDrag &&
      !lasso?.active &&
      !shareRangeDrag &&
      !scrubbingPlayhead
    ) {
      studio.seek(axisUs);
    }
  }

  function selectInLasso(rect: { x0: number; y0: number; x1: number; y1: number }): void {
    if (!lanesInnerEl) return;
    const x0 = Math.min(rect.x0, rect.x1);
    const x1 = Math.max(rect.x0, rect.x1);
    const y0 = Math.min(rect.y0, rect.y1);
    const y1 = Math.max(rect.y0, rect.y1);
    const ids: string[] = [];
    for (const node of lanesInnerEl.querySelectorAll<HTMLElement>('.tl-clip[data-clip-id]')) {
      const r = node.getBoundingClientRect();
      if (r.right >= x0 && r.left <= x1 && r.bottom >= y0 && r.top <= y1 && node.dataset.clipId) {
        ids.push(node.dataset.clipId);
      }
    }
    studio.setSelection(ids);
  }

  function startHeightDrag(event: PointerEvent): void {
    if (controlledTimelineHeight !== undefined || event.button !== 0) return;
    event.preventDefault();
    heightDrag = { startY: event.clientY, startHeight: localTimelineHeightPx };
  }

  async function onLinkButton(): Promise<void> {
    if (studio.linkPendingClipId) {
      studio.linkPendingClipId = null;
      app.notify('info', 'Liaison de clips en attente annulée.');
      return;
    }
    if (!studio.selectedClipId) return;
    if (studio.linkedSelected) {
      await studio.toggleLinkSelection();
      return;
    }
    studio.linkPendingClipId = studio.selectedClipId;
    app.notify('info', 'Choisis le second clip à lier.');
  }

  function updateRulerHover(event: PointerEvent): void {
    if (clipDrag) {
      rulerHover = null;
      return;
    }
    const el = event.currentTarget as HTMLElement;
    const rect = el.getBoundingClientRect();
    const sectionRect = sectionEl?.getBoundingClientRect();
    rulerHover = {
      us: clientXToUs(event.clientX, el),
      x: event.clientX,
      top: rect.top,
      height: Math.max(0, (sectionRect?.bottom ?? rect.bottom) - rect.top - 4),
    };
  }

  function handleWindowPointerMove(event: PointerEvent): void {
    lastPointerPos = { x: event.clientX, y: event.clientY, ctrlKey: event.ctrlKey };
    if (heightDrag) {
      localTimelineHeightPx = Math.max(180, Math.min(620, heightDrag.startHeight - (event.clientY - heightDrag.startY)));
      return;
    }
    if (workTranslateDrag) {
      const deltaUs = ((event.clientX - workTranslateDrag.startClientX) / pxPerSec) * 1_000_000;
      const span = workTranslateDrag.origOutUs - workTranslateDrag.origInUs;
      const inUs = Math.max(0, Math.min(snapWithGuide(workTranslateDrag.origInUs + deltaUs, event.ctrlKey).us, Math.max(0, studio.durationUs - span)));
      workTranslateDrag = { ...workTranslateDrag, previewInUs: inUs, previewOutUs: inUs + span };
      return;
    }
    if (workHandleDrag && rulerViewportEl) {
      const inner = rulerViewportEl.firstElementChild as HTMLElement | null;
      if (inner) {
        const rawUs = snapWithGuide(clientXToUs(event.clientX, inner), event.ctrlKey).us;
        const oneFrameUs = Math.max(1, Math.round(1_000_000 / Math.max(1, fps)));
        if (workHandleDrag === 'in') {
          const maxIn = studio.workArea.outUs !== null ? Math.max(0, studio.workArea.outUs - oneFrameUs) : rawUs;
          studio.workArea = { ...studio.workArea, inUs: alignUsToFrame(Math.min(rawUs, maxIn)) };
        } else {
          const minOut = studio.workArea.inUs !== null ? studio.workArea.inUs + oneFrameUs : oneFrameUs;
          studio.workArea = { ...studio.workArea, outUs: alignUsToFrame(Math.max(rawUs, minOut)) };
        }
      }
      return;
    }
    if (shareRangeDrag && lanesInnerEl) {
      shareRangeDrag = { ...shareRangeDrag, currentUs: snapWithGuide(clientXToUs(event.clientX, lanesInnerEl), event.ctrlKey).us };
      return;
    }
    if (scrubbingPlayhead && rulerViewportEl) {
      const inner = rulerViewportEl.firstElementChild as HTMLElement | null;
      if (inner) studio.seek(clientXToUs(event.clientX, inner));
      return;
    }
    if (lasso) {
      const active = lasso.active || Math.abs(event.clientX - lasso.x0) > 4 || Math.abs(event.clientY - lasso.y0) > 4;
      lasso = { ...lasso, x1: event.clientX, y1: event.clientY, active };
      return;
    }
    if (!clipDrag) return;
    const { next, becameMoved } = updateClipDragOnMove(clipDrag, event, buildDragMoveCtx());
    clipDrag = applyCreateTrackCap(next);
    if (becameMoved) {
      try {
        tracksScrollEl?.setPointerCapture(next.pointerId);
        activeDragPointerId = next.pointerId;
      } catch {
        // ignore if pointer already released
      }
      ensureAutoScroll();
    }
  }

  function handleWindowPointerUp(): void {
    stopAutoScroll();
    releaseActiveDragPointer();
    if (heightDrag) {
      persistTimelineHeight(localTimelineHeightPx);
      heightDrag = null;
      return;
    }
    if (workTranslateDrag) {
      const d = workTranslateDrag;
      workTranslateDrag = null;
      studio.workArea = { ...studio.workArea, inUs: d.previewInUs, outUs: d.previewOutUs };
      return;
    }
    if (workHandleDrag) {
      workHandleDrag = null;
      return;
    }
    if (shareRangeDrag) {
      const { startUs, currentUs } = shareRangeDrag;
      shareRangeDrag = null;
      studio.setTimelineDragActive(false);
      if (Math.abs(currentUs - startUs) >= 100_000) studio.addShareRange(startUs, currentUs);
      return;
    }
    if (scrubbingPlayhead) scrubbingPlayhead = false;
    if (lasso) {
      const rect = lasso;
      lasso = null;
      if (rect.active) selectInLasso(rect);
      else if (lanesInnerEl) {
        studio.seek(clientXToUs(rect.x0, lanesInnerEl));
        studio.selectClip(null);
      }
      return;
    }
    if (!clipDrag) return;
    const d = clipDrag;
    clipDrag = null;
    studio.setTimelineDragActive(false);
    if (!d.moved) {
      if (d.mode === 'move') {
        suppressNextClipClick = true;
        window.setTimeout(() => (suppressNextClipClick = false), 140);
        if (studio.linkPendingClipId && studio.linkPendingClipId !== d.clipId) {
          const pending = studio.linkPendingClipId;
          studio.linkPendingClipId = null;
          studio.setSelection([pending, d.clipId]);
          void studio.toggleLinkSelection(d.clipId);
        } else if (d.ctrlKey || d.shiftKey) {
          studio.selectClip(d.clipId, true);
        } else if (d.wasAlreadySelected && studio.selectedClipIds.length > 1) {
          studio.selectClip(d.clipId, false);
        } else if (!studio.selectedClipIds.includes(d.clipId)) {
          studio.selectClip(d.clipId, false);
        }
      }
      return;
    }
    suppressNextClipClick = true;
    window.setTimeout(() => (suppressNextClipClick = false), 120);
    if (d.targetTrackLocked) {
      app.notify('info', 'Piste verrouillée : déplacement ignoré.');
      return;
    }
    void commitClipDragAction(d, studio);
  }

  function onWindowKeyDown(event: KeyboardEvent): void {
    handleTimelineKeyDown(event, studio, {
      setWorkAreaIn,
      setWorkAreaOut,
      markWorkAreaOnSelectedClip,
      clearWorkArea,
      fitZoom,
      onEscape: () => {
        ctxMenu = null;
        renameModal = null;
        quickActionsOpen = false;
        markerModalOpen = false;
        workScopeOpen = false;
        shareScopeOpen = null;
        studio.toolMode = 'pointer';
        cancelActiveTimelineDrags();
        if (studio.linkPendingClipId) {
          studio.linkPendingClipId = null;
          app.notify('info', 'Liaison de clips en attente annulée.');
        }
      },
    });
  }

  function effectiveTrackForClip(clip: UnifiedClipRef): string {
    if (!clipDrag || clipDrag.mode !== 'move' || !clipDrag.movingClipIds.includes(clip.clipId)) return clip.trackId;
    const origin = clipDrag.origins[clip.clipId];
    if (origin && origin.trackId === clipDrag.origTrackId) {
      return clipDrag.createTrackOnDrop ? '__creating_new_track__' : clipDrag.previewTrackId;
    }
    return origin?.trackId ?? clip.trackId;
  }

  function effectiveBoundsForClip(clip: UnifiedClipRef): { startUs: number; durationUs: number; dragging: boolean } {
    if (!clipDrag || !clipDrag.movingClipIds.includes(clip.clipId)) {
      return { startUs: clip.startUs, durationUs: clip.durationUs, dragging: false };
    }
    if (clipDrag.mode === 'move') {
      const origin = clipDrag.origins[clip.clipId];
      return { startUs: Math.max(0, (origin?.startUs ?? clip.startUs) + clipDrag.deltaUs), durationUs: origin?.durationUs ?? clip.durationUs, dragging: clipDrag.moved };
    }
    return { startUs: clipDrag.previewStartUs, durationUs: clipDrag.previewDurationUs, dragging: clipDrag.moved };
  }

  import '../../styles/studio-timeline-strip.css';
</script>

<svelte:window
  onpointermove={handleWindowPointerMove}
  onpointerup={handleWindowPointerUp}
  onpointercancel={cancelActiveTimelineDrags}
  onblur={cancelActiveTimelineDrags}
  ondragstart={(e) => {
    const kind = detectExternalDragKind(e.dataTransfer);
    if (kind) activeExternalDragKind = kind;
  }}
  ondragenter={(e) => {
    windowDragDepth += 1;
    const kind = detectExternalDragKind(e.dataTransfer);
    if (kind) activeExternalDragKind = kind;
  }}
  ondragover={(e) => {
    if (!activeExternalDragKind) {
      const kind = detectExternalDragKind(e.dataTransfer);
      if (kind) activeExternalDragKind = kind;
    }
  }}
  ondragleave={() => {
    windowDragDepth = Math.max(0, windowDragDepth - 1);
    if (windowDragDepth === 0) resetExternalDragState();
  }}
  ondrop={() => resetExternalDragState()}
  ondragend={() => resetExternalDragState()}
  onkeydown={onWindowKeyDown}
  onclick={() => {
    ctxMenu = null;
    quickActionsOpen = false;
    workScopeOpen = false;
    shareScopeOpen = null;
  }}
/>

<section
  class="studio-timeline"
  class:expanded-timeline={expandedTimeline}
  class:compact-headers={timelineViewport.compactTrackHeaders}
  bind:this={sectionEl}
  style="height:{resolvedTimelineHeightPx}px; --tl-head-w:{headW}px;"
>
  {#if controlledTimelineHeight === undefined}
    <div
      class="tl-resize-grip"
      role="separator"
      aria-label="Redimensionner la hauteur de la timeline"
      title="Glisser pour redimensionner la hauteur de la timeline"
      onpointerdown={startHeightDrag}
    ></div>
  {/if}
  <TimelineChronologiesBar {comp} bind:ctxMenu />

  <TimelineToolbar
    {comp}
    {fps}
    bind:pxPerSec
    {rhythmView}
    {onLinkButton}
    {zoomAtPlayhead}
    {recenterOnPlayhead}
    {fitZoom}
  />

  {#if rhythmView && studio.shareSelectionEnabled}
    <TimelineShareBar {fps} bind:shareScopeOpen />
  {/if}

  <TimelineWorkAreaBar
    {comp}
    bind:workScopeOpen
    bind:quickActionsOpen
    bind:markerModalOpen
    {displayedWorkArea}
    {workAreaDurationUs}
    {workAreaFrameCount}
    {workAreaScopeLabel}
    {hiddenTrackIds}
    {canAnimateStill}
    {canFindBroll}
    {canCutAudio}
    {canSubrender}
    {workAreaIncludesTrack}
    {clearWorkArea}
  />

  {#if !comp}
    <div class="empty-box" style="margin:12px;">
      Timeline prête — créez un montage ou déposez un média pour commencer.
    </div>
  {:else}
    <TimelineRuler
      {comp}
      {visibleTrackCount}
      {laneWidthPx}
      {pxPerSec}
      bind:rulerViewportEl
      bind:scrubbingPlayhead
      bind:suppressRulerClick
      bind:workHandleDrag
      bind:workTranslateDrag
      bind:ctxMenu
      bind:rulerHover
      {displayedWorkArea}
      {rulerTicks}
      {seekFromPointer}
      {updateRulerHover}
      {clientXToUs}
      dragActive={Boolean(clipDrag)}
    />

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="tl-tracks-scroll"
      bind:this={tracksScrollEl}
      onscroll={syncHorizontalScroll}
      ondragover={(e) => {
        if (!createTrackDropActive || !tracksScrollEl) return;
        const rect = tracksScrollEl.getBoundingClientRect();
        if (e.clientY >= rect.bottom - 30) {
          tracksScrollEl.scrollTop += 14;
        } else if (e.clientY <= rect.top + 30) {
          tracksScrollEl.scrollTop = Math.max(0, tracksScrollEl.scrollTop - 14);
        }
      }}
      ondragleave={(e) => { if (e.currentTarget === e.target) externalDrop = null; }}
    >
      <div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {laneWidthPx}px);">
        <TimelineTrackHeaders
          {comp}
          {hiddenTrackIds}
          showSoloControls={motionMode}
          bind:selectedTrackId
          bind:ctxMenu
          bind:renameModal
          {createTrackDropActive}
          {createTrackDropArmed}
          {nextTrackLabel}
        />

        <TimelineTracksArea
          {comp}
          {hiddenTrackIds}
          {laneWidthPx}
          {pxPerSec}
          {fps}
          {rulerTicks}
          {disabledSet}
          {mutedSourceSet}
          {linkedClipIds}
          {firstVisibleTrackId}
          {displayedWorkArea}
          {shareRangeDrag}
          bind:externalDrop
          {clipDrag}
          bind:previewAxisUs
          {activeSnapGuideUs}
          {createTrackDropActive}
          {createTrackDropArmed}
          {newTrackMovingGhosts}
          {nextTrackLabel}
          {audioWaveforms}
          {videoThumbs}
          bind:lanesInnerEl
          bind:suppressNextClipClick
          bind:ctxMenu
          {effectiveTrackForClip}
          {effectiveBoundsForClip}
          {clipAssetPath}
          {workAreaIncludesTrack}
          {startLanePointerDown}
          {handleLanesPointerMove}
          {updateExternalDrop}
          {onLaneDrop}
          {onNewTrackDrop}
          {startClipPointer}
          {snapWithGuide}
          {clientXToUs}
        />
      </div>
    </div>

    {#if rulerHover && !clipDrag}
      <div
        class="tl-ruler-ghost"
        style="left:{rulerHover.x}px; top:{rulerHover.top}px; height:{rulerHover.height}px;"
      ></div>
    {/if}

    {#if lasso?.active}
      {@const lx = Math.min(lasso.x0, lasso.x1)}
      {@const ly = Math.min(lasso.y0, lasso.y1)}
      <div
        class="tl-lasso"
        style="left:{lx}px; top:{ly}px; width:{Math.abs(lasso.x1 - lasso.x0)}px; height:{Math.abs(lasso.y1 - lasso.y0)}px;"
      ></div>
    {/if}

    {#if clipDrag?.moved}
      {@const deltaUs =
        clipDrag.mode === 'trim-right'
          ? clipDrag.previewDurationUs - clipDrag.origDurationUs
          : clipDrag.deltaUs}
      {@const tracksTop = tracksScrollEl?.getBoundingClientRect().top ?? 0}
      {@const pillTop = Math.max(tracksTop + 4, clipDrag.pointerY - 26)}
      {@const pillLeft = Math.min(
        (typeof window !== 'undefined' ? window.innerWidth : 1280) - 190,
        Math.max(8, clipDrag.pointerX + 14),
      )}
      <div
        class="tl-delta-pill"
        class:collision={clipDrag.collision}
        class:insert={clipDrag.insertTrackAtIndex !== null}
        class:autostack={clipDrag.willAutoStack && clipDrag.insertTrackAtIndex === null}
        style="left:{pillLeft}px; top:{pillTop}px;"
      >
        {#if clipDrag.targetTrackLocked}
          Piste verrouillée
        {:else if clipDrag.insertTrackAtIndex !== null}
          + Nouvelle piste · Δ {formatDeltaSeconds(deltaUs)}s
        {:else if clipDrag.willAutoStack}
          Empilement auto · Δ {formatDeltaSeconds(deltaUs)}s
        {:else}
          Δ {formatDeltaSeconds(deltaUs)}s{clipDrag.movingClipIds.length > 1 ? ` · ${clipDrag.movingClipIds.length} clips` : ''}
        {/if}
      </div>
    {/if}
  {/if}
</section>

<TimelineContextMenu
  bind:ctxMenu
  {disabledSet}
  {mutedSourceSet}
  {linkedClipIds}
  onRename={(next) => (renameModal = next)}
  onMarkWorkAreaOnSelectedClip={markWorkAreaOnSelectedClip}
/>

<TimelineModals bind:markerModalOpen bind:renameModal />
