<script lang="ts">
  import '../../styles/studio-timeline-strip.css';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import { timelineViewport } from '../../lib/studio/timelineViewport.svelte';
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
    MAX_COMPOSITION_TRACKS, buildRulerTicks, computeMajorStepSec, formatDeltaSeconds,
    handleTimelineLaneDrop, nextDefaultTrackName, persistTimelineHeight, readStoredTimelineHeight,
    snapTimelineUs, sourceLimitForClip, type CtxMenuState, type RenameModalState,
  } from './timeline/timelineHelpers';
  import {
    canExternalDragCreateTrack, commitClipDragAction, computeAutoScrollDelta, computeSnapWithGuide,
    detectExternalDragKind, handleNewTrackDropAction, updateClipDragOnMove,
    type ClipDragState, type ExternalDragKind, type ExternalDropPreview,
  } from './timeline/timelineDrag';
  import { handleTimelineKeyDown } from './timeline/timelineShortcuts';
  import {
    alignUsToCompFrame, applyUnmovedClipClick, centeredScrollLeft, workAreaForCurrentClip, buildExternalDropState, buildNewTrackMovingGhosts,
    computeClipDragPill, computeFitZoomPx, computeHiddenTrackIds, computeWorkAreaSummary,
    computeWorkHandlePatch, createInitialClipDrag, handleStripWheelEvent, prefetchClipMediaVisuals,
    resolveEffectiveBoundsForClip, resolveEffectiveTrackForClip, stepAutoScrollContainer, zoomStripAtPlayhead,
  } from './timeline/studioTimelineStripLogic';
  import { app } from '../../lib/state.svelte';
  import { studio, type UnifiedClipRef } from '../../lib/studio.svelte';
  import { attachNonPassiveWheel } from '../../lib/timelineWheel';
  import { registerMontageScrollHost } from './timeline/montageScrollHost';

  let {
    expandedTimeline = false, rhythmView = false, motionMode = false, timelineHeightPx: controlledTimelineHeight,
  }: { expandedTimeline?: boolean; rhythmView?: boolean; motionMode?: boolean; timelineHeightPx?: number } = $props();

  $effect(() => { if (!rhythmView && studio.shareSelectionEnabled) { studio.shareSelectionEnabled = false; studio.linkPendingClipId = null; } });

  let pxPerSec = $state(timelineViewport.pxPerSec);
  let lastSyncedPx = timelineViewport.pxPerSec;
  let scrollRestored = false;
  $effect(() => { const s = timelineViewport.pxPerSec; if (s !== lastSyncedPx) { lastSyncedPx = s; pxPerSec = s; } });
  $effect(() => { if (pxPerSec !== lastSyncedPx) { const c = timelineViewport.setPxPerSec(pxPerSec); lastSyncedPx = c; if (pxPerSec !== c) pxPerSec = c; } });
  $effect(() => { if (tracksScrollEl && !scrollRestored) { scrollRestored = true; if (timelineViewport.scrollLeft > 0) { tracksScrollEl.scrollLeft = timelineViewport.scrollLeft; syncHScroll(); } } });

  let rulerViewportEl = $state<HTMLElement | null>(null);
  let tracksScrollEl = $state<HTMLElement | null>(null);
  let ctxMenu = $state<CtxMenuState>(null);
  let renameModal = $state<RenameModalState>(null);
  let selectedTrackId = $state<string | null>(null);
  let scrubbingPlayhead = $state(false);
  let quickActionsOpen = $state(false);
  let markerModalOpen = $state(false);
  let workHandleDrag = $state<'in' | 'out' | null>(null);
  let workTranslateDrag = $state<{ startClientX: number; origInUs: number; origOutUs: number; previewInUs: number; previewOutUs: number } | null>(null);
  let shareRangeDrag = $state<{ startUs: number; currentUs: number } | null>(null);
  let shareScopeOpen = $state<number | null>(null);
  let workScopeOpen = $state(false);
  let localHeightPx = $state(readStoredTimelineHeight());
  const resolvedHeightPx = $derived(controlledTimelineHeight ?? localHeightPx);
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
  let lastPtr = { x: 0, y: 0, ctrlKey: false };
  let activeDragPtrId: number | null = null;
  let clipDrag = $state<ClipDragState | null>(null);
  let externalDrop = $state<ExternalDropPreview | null>(null);
  let activeExtKind = $state<ExternalDragKind | null>(null);
  let winDragDepth = 0;
  let audioWaveforms = $state<Record<string, number[]>>({});
  let videoThumbs = $state<Record<string, string>>({});

  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const totalSecs = $derived(Math.max(24, Math.ceil(studio.durationUs / 1_000_000) + 8));
  const laneWidthPx = $derived(Math.max(760, totalSecs * pxPerSec));
  const disabledSet = $derived(new Set(comp?.disabled_clip_ids ?? []));
  const mutedSourceSet = $derived(new Set(comp?.source_audio_muted_clip_ids ?? []));
  const lockedTrackIds = $derived(new Set((comp?.tracks ?? []).filter((t) => t.locked).map((t) => t.track_id)));
  const linkedClipIds = $derived(new Set((comp?.linked_clip_groups ?? []).flat()));
  const hiddenTrackIds = $derived(computeHiddenTrackIds({ foldedIds: studio.foldedTemplateHiddenTrackIds(), motionMode, hideShyTracks: motionWorkspace.hideShyTracks, shyTrackIds: motionWorkspace.shyTrackIds, isolationTrackIds: motionWorkspace.isolationContext?.trackIds ?? null, tracks: comp?.tracks ?? [] }));
  const visibleTrackCount = $derived((comp?.tracks ?? []).filter((t) => !hiddenTrackIds.has(t.track_id)).length);
  const canCreateTrack = $derived(Boolean(comp) && (comp?.tracks.length ?? 0) < MAX_COMPOSITION_TRACKS && !studio.shareSelectionEnabled);
  const createTrackDropActive = $derived(canCreateTrack && ((clipDrag?.mode === 'move' && clipDrag.moved) || canExternalDragCreateTrack(activeExtKind)));
  const createTrackDropArmed = $derived(createTrackDropActive && ((clipDrag?.mode === 'move' && clipDrag.moved && clipDrag.insertTrackAtIndex !== null && clipDrag.insertTrackAtIndex >= (comp?.tracks.length ?? 0)) || (externalDrop?.belowLast ?? false)));
  const nextTrackLabel = $derived(comp ? nextDefaultTrackName(comp.tracks) : 'Piste 1');
  const newTrackMovingGhosts = $derived(buildNewTrackMovingGhosts(createTrackDropActive, clipDrag, studio.allClips));
  const majorStepSec = $derived(computeMajorStepSec(fps > 0 ? 1 / fps : 1 / 30, pxPerSec));
  const rulerTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec / 5));
  const displayedWorkArea = $derived(workTranslateDrag ? { inUs: workTranslateDrag.previewInUs, outUs: workTranslateDrag.previewOutUs, trackIds: studio.workArea.trackIds } : studio.workArea);
  const wa = $derived(computeWorkAreaSummary(displayedWorkArea, studio.allClips, comp, fps));
  const activeSnapGuideUs = $derived(clipDrag?.snapGuideUs ?? externalDrop?.snapGuideUs ?? null);
  const dragPill = $derived(clipDrag?.moved ? computeClipDragPill(clipDrag, tracksScrollEl, formatDeltaSeconds) : null);

  $effect(() => registerMontageScrollHost(tracksScrollEl, () => headW, () => hiddenTrackIds, syncHScroll));

  function clipAssetPath(c: UnifiedClipRef): string | null { return c.assetId ? (comp?.assets.find((a) => a.asset_id === c.assetId)?.path ?? null) : null; }

  $effect(() => prefetchClipMediaVisuals({ allClips: studio.allClips, clipAssetPath, audioWaveforms, videoThumbs, onWaveform: (p, peaks) => (audioWaveforms = { ...audioWaveforms, [p]: peaks }), onThumb: (p, url) => (videoThumbs = { ...videoThumbs, [p]: url }) }));
  $effect(() => { if (!sectionEl) return; const ro = new ResizeObserver((es) => { laneHeadersWidth = (es[0]?.contentRect.width ?? 0) >= 1180 ? 220 : 172; }); ro.observe(sectionEl); return () => ro.disconnect(); });
  $effect(() => attachNonPassiveWheel(sectionEl, (event) => handleStripWheelEvent({ event, wrap: tracksScrollEl, pxPerSec, headW, setPx: (n) => (pxPerSec = n), onSync: syncHScroll })));

  const workAreaIncludesTrack = (id: string) => !displayedWorkArea.trackIds || displayedWorkArea.trackIds.includes(id);
  const syncHScroll = () => { if (rulerViewportEl && tracksScrollEl) rulerViewportEl.scrollLeft = tracksScrollEl.scrollLeft; if (tracksScrollEl) timelineViewport.setScrollLeft(tracksScrollEl.scrollLeft); };
  const clientXToUs = (x: number, el: HTMLElement) => Math.max(0, Math.round((Math.max(0, x - el.getBoundingClientRect().left) / pxPerSec) * 1_000_000));
  const seekFromPointer = (ev: MouseEvent) => { if (!clipDrag?.moved && !shareRangeDrag) studio.seek(clientXToUs(ev.clientX, ev.currentTarget as HTMLElement)); };
  const fitZoom = () => { pxPerSec = computeFitZoomPx(tracksScrollEl, headW, studio.durationUs); if (tracksScrollEl) tracksScrollEl.scrollLeft = 0; syncHScroll(); };
  const recenterOnPlayhead = () => { if (!tracksScrollEl) return; tracksScrollEl.scrollLeft = centeredScrollLeft(studio.playheadUs, pxPerSec, tracksScrollEl.clientWidth, headW); syncHScroll(); };
  const zoomAtPlayhead = (factor: number) => zoomStripAtPlayhead({ factor, pxPerSec, playheadUs: studio.playheadUs, tracksScrollEl, setPx: (n) => (pxPerSec = n), onSync: syncHScroll });

  const alignUs = (us: number) => alignUsToCompFrame(us, comp, studio.durationUs);
  const setWorkAreaIn = () => { const i = alignUs(studio.playheadUs); const o = studio.workArea.outUs; studio.workArea = { inUs: i, outUs: o !== null && o > i ? o : null, trackIds: studio.workArea.trackIds }; };
  const setWorkAreaOut = () => { const o = alignUs(studio.playheadUs); const i = studio.workArea.inUs; studio.workArea = { inUs: i !== null && i < o ? i : null, outUs: o, trackIds: studio.workArea.trackIds }; };
  const clearWorkArea = () => { studio.workArea = { inUs: null, outUs: null, trackIds: null }; quickActionsOpen = false; };
  const markWorkAreaOnSelectedClip = () => { const area = workAreaForCurrentClip(studio, alignUs); if (area) studio.workArea = { ...studio.workArea, ...area }; };
  const snapUs = (us: number, id?: string) => snapTimelineUs(us, fps, studio.autoSnap, pxPerSec, studio.playheadUs, comp?.timeline_markers ?? [], studio.allClips, id);
  const snapWithGuide = (us: number, bypass: boolean, ids?: Set<string>) => computeSnapWithGuide(us, fps, studio.autoSnap, bypass, pxPerSec, studio.playheadUs, comp?.timeline_markers ?? [], studio.allClips, ids);
  const sourceLimitUs = (id: string) => sourceLimitForClip(id, studio.allClips, comp?.assets ?? []);
  const dragCtx = () => ({ pxPerSec, lanesWrapEl: tracksScrollEl, lanesInnerEl, tracksScrollEl, canCreateTrack, totalTracksCount: comp?.tracks.length ?? 0, lockedTrackIds, allClips: studio.allClips, snapWithGuide, sourceLimitUs });
  const applyCap = (n: ClipDragState): ClipDragState => (canCreateTrack ? n : { ...n, createTrackOnDrop: false, insertTrackAtIndex: null });

  function stopAutoScroll(): void { if (autoScrollRaf !== null) { window.cancelAnimationFrame(autoScrollRaf); autoScrollRaf = null; } }
  function releaseDragPtr(): void { if (activeDragPtrId !== null) { try { tracksScrollEl?.releasePointerCapture(activeDragPtrId); } catch {} activeDragPtrId = null; } }
  function ensureAutoScroll(): void {
    if (autoScrollRaf !== null) return;
    const step = () => {
      if (!clipDrag?.moved) { autoScrollRaf = null; return; }
      const { dx, dy } = computeAutoScrollDelta(lastPtr.x, lastPtr.y, tracksScrollEl, headW);
      if (stepAutoScrollContainer(tracksScrollEl, dx, dy, syncHScroll) && clipDrag) clipDrag = applyCap(updateClipDragOnMove(clipDrag, { clientX: lastPtr.x, clientY: lastPtr.y, ctrlKey: lastPtr.ctrlKey }, dragCtx()).next);
      autoScrollRaf = window.requestAnimationFrame(step);
    };
    autoScrollRaf = window.requestAnimationFrame(step);
  }
  function cancelDrags(): void { stopAutoScroll(); releaseDragPtr(); clipDrag = null; workTranslateDrag = null; workHandleDrag = null; shareRangeDrag = null; scrubbingPlayhead = false; externalDrop = null; activeExtKind = null; winDragDepth = 0; studio.setTimelineDragActive(false); }
  function resetExtDrag(): void { winDragDepth = 0; activeExtKind = null; externalDrop = null; }

  function updateExternalDrop(ev: DragEvent, trackId: string | null, belowLast: boolean, hoverClipId: string | null = null): void {
    const res = buildExternalDropState({ ev, activeKind: activeExtKind, trackId, belowLast, hoverClipId, canCreateTrack, lockedTrackIds, rawUs: lanesInnerEl ? clientXToUs(ev.clientX, lanesInnerEl) : studio.playheadUs, snapWithGuide });
    if (res) { activeExtKind = res.kind; externalDrop = res.preview; }
  }
  function onLaneDrop(ev: DragEvent, trackId: string): void {
    ev.preventDefault(); resetExtDrag();
    const dropUs = snapWithGuide(clientXToUs(ev.clientX, lanesInnerEl ?? (ev.currentTarget as HTMLElement)), ev.ctrlKey).us;
    if (ev.dataTransfer?.files?.length) { void studio.importDroppedFiles(ev.dataTransfer.files, { startUs: dropUs, trackId, insertOnTimeline: true }); return; }
    handleTimelineLaneDrop(ev, dropUs, trackId, studio);
  }
  async function onNewTrackDrop(ev: DragEvent): Promise<void> {
    ev.preventDefault(); resetExtDrag();
    if (canCreateTrack) await handleNewTrackDropAction(ev, snapWithGuide(lanesInnerEl ? clientXToUs(ev.clientX, lanesInnerEl) : studio.playheadUs, ev.ctrlKey).us, studio);
  }
  function startClipPointer(ev: PointerEvent, clip: UnifiedClipRef, mode: 'move' | 'trim-left' | 'trim-right'): void {
    if (ev.button !== 0 || studio.shareSelectionEnabled || lockedTrackIds.has(clip.trackId) || (studio.toolMode === 'split' && mode === 'move')) return;
    ev.preventDefault(); ev.stopPropagation();
    const res = createInitialClipDrag({ ev, clip, mode, selectedClipIds: studio.selectedClipIds, linkedGroups: comp?.linked_clip_groups ?? [], allClips: studio.allClips, lockedTrackIds, scrollLeft: tracksScrollEl?.scrollLeft ?? 0 });
    if (res.lockedLinked) { app.notify('info', 'Une piste liée à cette sélection est verrouillée.'); return; }
    lastPtr = { x: ev.clientX, y: ev.clientY, ctrlKey: ev.ctrlKey }; rulerHover = null;
    if (!(ev.ctrlKey || ev.shiftKey) && !studio.linkPendingClipId && !res.wasAlreadySelected) studio.selectClip(clip.clipId, false);
    studio.setTimelineDragActive(true); clipDrag = res.drag;
  }
  function startLanePointerDown(ev: PointerEvent): void {
    if (ev.button !== 0 || studio.toolMode === 'split' || !studio.shareSelectionEnabled || !lanesInnerEl) return;
    const s = snapUs(clientXToUs(ev.clientX, lanesInnerEl));
    shareRangeDrag = { startUs: s, currentUs: s }; studio.setTimelineDragActive(true);
  }
  function handleLanesPointerMove(ev: PointerEvent): void {
    if (!lanesInnerEl || (!studio.previewAxisEnabled && studio.toolMode !== 'split')) { if (previewAxisUs !== null) previewAxisUs = null; return; }
    const axisUs = snapWithGuide(clientXToUs(ev.clientX, lanesInnerEl), ev.ctrlKey).us;
    previewAxisUs = axisUs;
    if (studio.previewAxisEnabled && !studio.playing && !clipDrag && !shareRangeDrag && !scrubbingPlayhead) studio.seek(axisUs);
  }
  function onWinMove(ev: PointerEvent): void {
    lastPtr = { x: ev.clientX, y: ev.clientY, ctrlKey: ev.ctrlKey };
    if (heightDrag) { localHeightPx = Math.max(180, Math.min(620, heightDrag.startHeight - (ev.clientY - heightDrag.startY))); return; }
    if (workTranslateDrag) {
      const span = workTranslateDrag.origOutUs - workTranslateDrag.origInUs;
      const inUs = Math.max(0, Math.min(snapWithGuide(workTranslateDrag.origInUs + ((ev.clientX - workTranslateDrag.startClientX) / pxPerSec) * 1_000_000, ev.ctrlKey).us, Math.max(0, studio.durationUs - span)));
      workTranslateDrag = { ...workTranslateDrag, previewInUs: inUs, previewOutUs: inUs + span }; return;
    }
    if (workHandleDrag && rulerViewportEl?.firstElementChild) {
      studio.workArea = computeWorkHandlePatch({ handle: workHandleDrag, rawUs: snapWithGuide(clientXToUs(ev.clientX, rulerViewportEl.firstElementChild as HTMLElement), ev.ctrlKey).us, fps, workArea: studio.workArea, alignUs });
      return;
    }
    if (shareRangeDrag && lanesInnerEl) { shareRangeDrag = { ...shareRangeDrag, currentUs: snapWithGuide(clientXToUs(ev.clientX, lanesInnerEl), ev.ctrlKey).us }; return; }
    if (scrubbingPlayhead && rulerViewportEl?.firstElementChild) { studio.seek(clientXToUs(ev.clientX, rulerViewportEl.firstElementChild as HTMLElement)); return; }
    if (!clipDrag) return;
    const { next, becameMoved } = updateClipDragOnMove(clipDrag, ev, dragCtx());
    clipDrag = applyCap(next);
    if (becameMoved) { try { tracksScrollEl?.setPointerCapture(next.pointerId); activeDragPtrId = next.pointerId; } catch {} ensureAutoScroll(); }
  }
  function onWinUp(): void {
    stopAutoScroll(); releaseDragPtr();
    if (heightDrag) { persistTimelineHeight(localHeightPx); heightDrag = null; return; }
    if (workTranslateDrag) { const d = workTranslateDrag; workTranslateDrag = null; studio.workArea = { ...studio.workArea, inUs: d.previewInUs, outUs: d.previewOutUs }; return; }
    if (workHandleDrag) { workHandleDrag = null; return; }
    if (shareRangeDrag) { const { startUs, currentUs } = shareRangeDrag; shareRangeDrag = null; studio.setTimelineDragActive(false); if (Math.abs(currentUs - startUs) >= 100_000) studio.addShareRange(startUs, currentUs); return; }
    if (scrubbingPlayhead) scrubbingPlayhead = false;
    if (!clipDrag) return;
    const d = clipDrag; clipDrag = null; if (!d.moved || d.targetTrackLocked) studio.setTimelineDragActive(false);
    suppressNextClipClick = true; window.setTimeout(() => (suppressNextClipClick = false), 140);
    if (!d.moved) { applyUnmovedClipClick(d, studio.selectedClipIds, (id, add) => studio.selectClip(id, add)); return; }
    if (d.targetTrackLocked) { app.notify('info', 'Piste verrouillée : déplacement ignoré.'); return; }
    void commitClipDragAction(d, studio).finally(() => studio.setTimelineDragActive(false));
  }
  async function onLinkButton(): Promise<void> {
    if (studio.linkPendingClipId) { studio.linkPendingClipId = null; app.notify('info', 'Liaison annulée.'); return; }
    if (!studio.selectedClipId) return;
    if (studio.linkedSelected) { await studio.toggleLinkSelection(); return; }
    studio.linkPendingClipId = studio.selectedClipId; app.notify('info', 'Choisis le second clip à lier.');
  }
  function updateRulerHover(ev: PointerEvent): void {
    if (clipDrag) { rulerHover = null; return; }
    const el = ev.currentTarget as HTMLElement; const r = el.getBoundingClientRect();
    rulerHover = { us: clientXToUs(ev.clientX, el), x: ev.clientX, top: r.top, height: Math.max(0, (sectionEl?.getBoundingClientRect().bottom ?? r.bottom) - r.top - 4) };
  }
</script>

<svelte:window
  onpointermove={onWinMove} onpointerup={onWinUp} onpointercancel={cancelDrags} onblur={cancelDrags}
  ondragstart={(e) => { const k = detectExternalDragKind(e.dataTransfer); if (k) activeExtKind = k; }}
  ondragenter={(e) => { winDragDepth += 1; const k = detectExternalDragKind(e.dataTransfer); if (k) activeExtKind = k; }}
  ondragover={(e) => { if (!activeExtKind) { const k = detectExternalDragKind(e.dataTransfer); if (k) activeExtKind = k; } }}
  ondragleave={() => { winDragDepth = Math.max(0, winDragDepth - 1); if (winDragDepth === 0) resetExtDrag(); }}
  ondrop={resetExtDrag} ondragend={resetExtDrag}
  onkeydown={(ev) => handleTimelineKeyDown(ev, studio, { setWorkAreaIn, setWorkAreaOut, markWorkAreaOnSelectedClip, clearWorkArea, fitZoom, onEscape: () => { ctxMenu = null; renameModal = null; quickActionsOpen = false; markerModalOpen = false; workScopeOpen = false; shareScopeOpen = null; studio.toolMode = 'pointer'; cancelDrags(); studio.linkPendingClipId = null; } })}
  onclick={() => { ctxMenu = null; quickActionsOpen = false; workScopeOpen = false; shareScopeOpen = null; }}
/>

<section class="studio-timeline" class:expanded-timeline={expandedTimeline} class:compact-headers={timelineViewport.compactTrackHeaders} bind:this={sectionEl} style="height:{resolvedHeightPx}px; --tl-head-w:{headW}px;">
  {#if controlledTimelineHeight === undefined}
    <div class="tl-resize-grip" role="separator" aria-label="Redimensionner" onpointerdown={(e) => { if (e.button === 0) { e.preventDefault(); heightDrag = { startY: e.clientY, startHeight: localHeightPx }; } }}></div>
  {/if}
  <TimelineChronologiesBar {comp} bind:ctxMenu />
  <TimelineToolbar {comp} {fps} bind:pxPerSec {rhythmView} {onLinkButton} {zoomAtPlayhead} {recenterOnPlayhead} {fitZoom} />
  {#if rhythmView && studio.shareSelectionEnabled}<TimelineShareBar {fps} bind:shareScopeOpen />{/if}
  <TimelineWorkAreaBar {comp} bind:workScopeOpen bind:quickActionsOpen bind:markerModalOpen {displayedWorkArea} workAreaDurationUs={wa.durationUs} workAreaFrameCount={wa.frameCount} workAreaScopeLabel={wa.scopeLabel} {hiddenTrackIds} canAnimateStill={wa.canAnimateStill} canFindBroll={wa.canFindBroll} canCutAudio={wa.canCutAudio} canSubrender={wa.canSubrender} {workAreaIncludesTrack} {clearWorkArea} />

  {#if !comp}
    <div class="empty-box" style="margin:12px;">Timeline prête — créez un montage ou déposez un média pour commencer.</div>
  {:else}
    <TimelineRuler {comp} {visibleTrackCount} {laneWidthPx} {pxPerSec} bind:rulerViewportEl bind:scrubbingPlayhead bind:suppressRulerClick bind:workHandleDrag bind:workTranslateDrag bind:ctxMenu bind:rulerHover {displayedWorkArea} {rulerTicks} {seekFromPointer} {updateRulerHover} {clientXToUs} dragActive={Boolean(clipDrag)} />

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="tl-tracks-scroll" bind:this={tracksScrollEl} onscroll={syncHScroll} ondragover={(e) => { if (!createTrackDropActive || !tracksScrollEl) return; const r = tracksScrollEl.getBoundingClientRect(); if (e.clientY >= r.bottom - 30) tracksScrollEl.scrollTop += 14; else if (e.clientY <= r.top + 30) tracksScrollEl.scrollTop = Math.max(0, tracksScrollEl.scrollTop - 14); }} ondragleave={(e) => { if (e.currentTarget === e.target) externalDrop = null; }}>
      <div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {laneWidthPx}px);">
        <TimelineTrackHeaders {comp} {hiddenTrackIds} showSoloControls={motionMode} bind:selectedTrackId bind:ctxMenu bind:renameModal {createTrackDropActive} {createTrackDropArmed} {nextTrackLabel} />
        <TimelineTracksArea
          {comp} {hiddenTrackIds} {laneWidthPx} {pxPerSec} {fps} {disabledSet} {mutedSourceSet} {linkedClipIds}
          {displayedWorkArea} {shareRangeDrag} bind:externalDrop {clipDrag} bind:previewAxisUs {activeSnapGuideUs}
          {createTrackDropActive} {createTrackDropArmed} {newTrackMovingGhosts} {nextTrackLabel}
          {audioWaveforms} {videoThumbs} bind:lanesInnerEl bind:suppressNextClipClick bind:ctxMenu
          effectiveTrackForClip={(c) => resolveEffectiveTrackForClip(c, clipDrag)}
          effectiveBoundsForClip={(c) => resolveEffectiveBoundsForClip(c, clipDrag)}
          {clipAssetPath} {workAreaIncludesTrack} {startLanePointerDown} {handleLanesPointerMove}
          {updateExternalDrop} {onLaneDrop} {onNewTrackDrop} {startClipPointer} {snapWithGuide} {clientXToUs}
        />
      </div>
    </div>

    {#if rulerHover && !clipDrag}<div class="tl-ruler-ghost" style="left:{rulerHover.x}px; top:{rulerHover.top}px; height:{rulerHover.height}px;"></div>{/if}
    {#if dragPill && clipDrag}
      <div class="tl-delta-pill" class:collision={clipDrag.collision} class:insert={clipDrag.insertTrackAtIndex !== null} class:autostack={clipDrag.willAutoStack && clipDrag.insertTrackAtIndex === null} style="left:{dragPill.left}px; top:{dragPill.top}px;">{dragPill.text}</div>
    {/if}
  {/if}
</section>

<TimelineContextMenu bind:ctxMenu {disabledSet} {mutedSourceSet} {linkedClipIds} onRename={(next) => (renameModal = next)} onMarkWorkAreaOnSelectedClip={markWorkAreaOnSelectedClip} />
<TimelineModals bind:markerModalOpen bind:renameModal />
