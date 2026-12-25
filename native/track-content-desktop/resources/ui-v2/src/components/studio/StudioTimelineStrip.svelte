<script lang="ts">
  import '../../styles/studio-timeline-strip.css';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import { timelineViewport } from '../../lib/studio/timelineViewport.svelte';
  import TimelineChronologiesBar from './timeline/TimelineChronologiesBar.svelte';
  import TimelineContextMenu from './timeline/TimelineContextMenu.svelte';
  import TimelineModals from './timeline/TimelineModals.svelte';
  import TimelineOverviewBar from './timeline/TimelineOverviewBar.svelte';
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
    commitClipDragAction, computeAutoScrollDelta, computeSnapWithGuide,
    detectExternalDragKind, handleNewTrackDropAction, updateClipDragOnMove,
    type ClipDragState, type ExternalDragKind, type ExternalDropPreview,
  } from './timeline/timelineDrag';
  import { handleTimelineKeyDown } from './timeline/timelineShortcuts';
  import {
    alignUsToCompFrame, applyUnmovedClipClick, autoScrollTracksOnDragOver, bindOverviewBarHandlers, centeredScrollLeft, workAreaForCurrentClip, buildExternalDropState, buildNewTrackMovingGhosts,
    computeClipDragPill, computeEmptyHiddenTrackIds, computeFitZoomPx, computeHiddenTrackIds, computeRulerHoverInfo, computeTimelineDropFlags, computeWorkAreaEdgePatch, computeWorkAreaSummary,
    computeWorkHandlePatch, createInitialClipDrag, executeStripLaneDrop, handleStripWheelEvent, mergeTrackIdSets, observeStripLayout, prefetchClipMediaVisuals,
    resolveEffectiveBoundsForClip, resolveEffectiveTrackForClip, resolveStripHoverAxisUs, stepAutoScrollContainer, stepWorkTranslateDrag, toggleStripLinkButton, zoomStripAtPlayhead,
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
  $effect(() => { if (pxPerSec !== lastSyncedPx) { lastSyncedPx = pxPerSec = timelineViewport.setPxPerSec(pxPerSec); } });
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
  let hScrollLeft = $state(0);
  let lanesViewportW = $state(1000);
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
  const baseHiddenTrackIds = $derived(computeHiddenTrackIds({ foldedIds: studio.foldedTemplateHiddenTrackIds(), motionMode, hideShyTracks: motionWorkspace.hideShyTracks, shyTrackIds: motionWorkspace.shyTrackIds, isolationTrackIds: motionWorkspace.isolationContext?.trackIds ?? null, tracks: comp?.tracks ?? [] }));
  const emptyHiddenTrackIds = $derived(computeEmptyHiddenTrackIds(timelineViewport.hideEmptyTracks, comp, studio.allClips, baseHiddenTrackIds));
  const hiddenTrackIds = $derived(mergeTrackIdSets(baseHiddenTrackIds, emptyHiddenTrackIds));
  const rowHeightPx = $derived(timelineViewport.rowHeightPx);
  const totalTrackCount = $derived(comp?.tracks.length ?? 0);
  const visibleTrackCount = $derived((comp?.tracks ?? []).filter((t) => !hiddenTrackIds.has(t.track_id)).length);
  const dropFlags = $derived(computeTimelineDropFlags({ comp, shareSelectionEnabled: studio.shareSelectionEnabled, clipDrag, activeExtKind, externalDrop, maxTracks: MAX_COMPOSITION_TRACKS }));
  const canCreateTrack = $derived(dropFlags.canCreateTrack);
  const createTrackDropActive = $derived(dropFlags.createTrackDropActive);
  const createTrackDropArmed = $derived(dropFlags.createTrackDropArmed);
  const overviewBarHandlers = bindOverviewBarHandlers(() => tracksScrollEl, (px) => (pxPerSec = px), () => syncHScroll());
  const nextTrackLabel = $derived(comp ? nextDefaultTrackName(comp.tracks) : 'Piste 1');
  const newTrackMovingGhosts = $derived(buildNewTrackMovingGhosts(createTrackDropActive, clipDrag, studio.allClips));
  const majorStepSec = $derived(computeMajorStepSec(fps > 0 ? 1 / fps : 1 / 30, pxPerSec));
  const rulerTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec / 5, hScrollLeft, lanesViewportW, pxPerSec));
  const displayedWorkArea = $derived(workTranslateDrag ? { inUs: workTranslateDrag.previewInUs, outUs: workTranslateDrag.previewOutUs, trackIds: studio.workArea.trackIds } : studio.workArea);
  const wa = $derived(computeWorkAreaSummary(displayedWorkArea, studio.allClips, comp, fps));
  const activeSnapGuideUs = $derived(clipDrag?.snapGuideUs ?? externalDrop?.snapGuideUs ?? null);
  const dragPill = $derived(clipDrag?.moved ? computeClipDragPill(clipDrag, tracksScrollEl, formatDeltaSeconds) : null);

  $effect(() => registerMontageScrollHost(tracksScrollEl, () => headW, () => hiddenTrackIds, syncHScroll));

  const clipAssetPath = (c: UnifiedClipRef) => (c.assetId ? (comp?.assets.find((a) => a.asset_id === c.assetId)?.path ?? null) : null);
  const clipAssetDurationUs = (c: UnifiedClipRef) => (c.assetId ? (comp?.assets.find((a) => a.asset_id === c.assetId)?.duration_us ?? 0) : 0);

  $effect(() => prefetchClipMediaVisuals({ allClips: studio.allClips, clipAssetPath, clipAssetDurationUs, audioWaveforms, videoThumbs, onWaveform: (p, peaks) => (audioWaveforms = { ...audioWaveforms, [p]: peaks }), onThumb: (p, url) => (videoThumbs = { ...videoThumbs, [p]: url }) }));
  $effect(() => observeStripLayout(sectionEl, () => headW, (lw, vw) => { laneHeadersWidth = lw; lanesViewportW = vw; }));
  $effect(() => attachNonPassiveWheel(sectionEl, (event) => handleStripWheelEvent({ event, wrap: tracksScrollEl, pxPerSec, headW, setPx: (n) => (pxPerSec = n), onSync: syncHScroll })));

  const workAreaIncludesTrack = (id: string) => !displayedWorkArea.trackIds || displayedWorkArea.trackIds.includes(id);
  const syncHScroll = () => { if (tracksScrollEl) { hScrollLeft = tracksScrollEl.scrollLeft; lanesViewportW = Math.max(240, tracksScrollEl.clientWidth - headW); if (rulerViewportEl) rulerViewportEl.scrollLeft = tracksScrollEl.scrollLeft; timelineViewport.setScrollLeft(tracksScrollEl.scrollLeft); } };
  const clientXToUs = (x: number, el: HTMLElement) => Math.max(0, Math.round((Math.max(0, x - el.getBoundingClientRect().left) / pxPerSec) * 1_000_000));
  const seekFromPointer = (ev: MouseEvent) => { if (!clipDrag?.moved && !shareRangeDrag) studio.seek(clientXToUs(ev.clientX, ev.currentTarget as HTMLElement)); };
  const fitZoom = () => { pxPerSec = computeFitZoomPx(tracksScrollEl, headW, studio.durationUs); if (tracksScrollEl) tracksScrollEl.scrollLeft = 0; syncHScroll(); };
  const recenterOnPlayhead = () => { if (!tracksScrollEl) return; tracksScrollEl.scrollLeft = centeredScrollLeft(studio.playheadUs, pxPerSec, tracksScrollEl.clientWidth, headW); syncHScroll(); };
  const zoomAtPlayhead = (factor: number) => zoomStripAtPlayhead({ factor, pxPerSec, playheadUs: studio.playheadUs, tracksScrollEl, setPx: (n) => (pxPerSec = n), onSync: syncHScroll });

  const alignUs = (us: number) => alignUsToCompFrame(us, comp, studio.durationUs);
  const setWorkAreaIn = () => (studio.workArea = computeWorkAreaEdgePatch('in', studio.playheadUs, studio.workArea, alignUs));
  const setWorkAreaOut = () => (studio.workArea = computeWorkAreaEdgePatch('out', studio.playheadUs, studio.workArea, alignUs));
  const clearWorkArea = () => { studio.workArea = { inUs: null, outUs: null, trackIds: null }; quickActionsOpen = false; };
  const markWorkAreaOnSelectedClip = () => { const a = workAreaForCurrentClip(studio, alignUs); if (a) studio.workArea = { ...studio.workArea, ...a }; };
  const snapUs = (us: number, id?: string) => snapTimelineUs(us, fps, studio.autoSnap, pxPerSec, studio.playheadUs, comp?.timeline_markers ?? [], studio.allClips, id);
  const snapWithGuide = (us: number, b: boolean, ids?: Set<string>) => computeSnapWithGuide(us, fps, studio.autoSnap, b, pxPerSec, studio.playheadUs, comp?.timeline_markers ?? [], studio.allClips, ids);
  const sourceLimitUs = (id: string) => sourceLimitForClip(id, studio.allClips, comp?.assets ?? []);
  const dragCtx = () => ({ pxPerSec, lanesWrapEl: tracksScrollEl, lanesInnerEl, tracksScrollEl, canCreateTrack, totalTracksCount: comp?.tracks.length ?? 0, lockedTrackIds, allClips: studio.allClips, snapWithGuide, sourceLimitUs });
  const applyCap = (n: ClipDragState): ClipDragState => (canCreateTrack ? n : { ...n, createTrackOnDrop: false, insertTrackAtIndex: null });

  const stopAutoScroll = () => { if (autoScrollRaf !== null) { window.cancelAnimationFrame(autoScrollRaf); autoScrollRaf = null; } };
  const releaseDragPtr = () => { if (activeDragPtrId !== null) { try { tracksScrollEl?.releasePointerCapture(activeDragPtrId); } catch {} activeDragPtrId = null; } };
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
  const cancelDrags = () => { stopAutoScroll(); releaseDragPtr(); clipDrag = workTranslateDrag = workHandleDrag = shareRangeDrag = externalDrop = activeExtKind = null; scrubbingPlayhead = false; winDragDepth = 0; studio.setTimelineDragActive(false); };
  const resetExtDrag = () => { winDragDepth = 0; activeExtKind = externalDrop = null; };

  function updateExternalDrop(ev: DragEvent, trackId: string | null, belowLast: boolean, hoverClipId: string | null = null): void {
    const res = buildExternalDropState({ ev, activeKind: activeExtKind, trackId, belowLast, hoverClipId, canCreateTrack, lockedTrackIds, rawUs: lanesInnerEl ? clientXToUs(ev.clientX, lanesInnerEl) : studio.playheadUs, snapWithGuide });
    if (res) { activeExtKind = res.kind; externalDrop = res.preview; }
  }
  const onLaneDrop = (ev: DragEvent, trackId: string) => { resetExtDrag(); executeStripLaneDrop(ev, trackId, snapWithGuide(clientXToUs(ev.clientX, lanesInnerEl ?? (ev.currentTarget as HTMLElement)), ev.ctrlKey).us, studio, handleTimelineLaneDrop); };
  async function onNewTrackDrop(ev: DragEvent): Promise<void> { ev.preventDefault(); resetExtDrag(); if (canCreateTrack) await handleNewTrackDropAction(ev, snapWithGuide(lanesInnerEl ? clientXToUs(ev.clientX, lanesInnerEl) : studio.playheadUs, ev.ctrlKey).us, studio); }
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
    const axisUs = resolveStripHoverAxisUs(ev, lanesInnerEl, studio.previewAxisEnabled || studio.toolMode === 'split', clientXToUs, (r, b) => snapWithGuide(r, b).us);
    previewAxisUs = axisUs;
    if (axisUs !== null && studio.previewAxisEnabled && !studio.playing && !clipDrag && !shareRangeDrag && !scrubbingPlayhead) studio.seek(axisUs);
  }
  function onWinMove(ev: PointerEvent): void {
    lastPtr = { x: ev.clientX, y: ev.clientY, ctrlKey: ev.ctrlKey };
    if (heightDrag) { localHeightPx = Math.max(180, Math.min(620, heightDrag.startHeight - (ev.clientY - heightDrag.startY))); return; }
    if (workTranslateDrag) {
      const snappedIn = snapWithGuide(workTranslateDrag.origInUs + ((ev.clientX - workTranslateDrag.startClientX) / pxPerSec) * 1_000_000, ev.ctrlKey).us;
      workTranslateDrag = stepWorkTranslateDrag(workTranslateDrag, ev.clientX, pxPerSec, studio.durationUs, snappedIn); return;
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
  const onLinkButton = () => toggleStripLinkButton(studio, (k, m) => app.notify(k, m));
  const updateRulerHover = (ev: PointerEvent) => (rulerHover = computeRulerHoverInfo(ev, sectionEl, clipDrag, clientXToUs));
</script>

<svelte:window
  onpointermove={onWinMove} onpointerup={onWinUp} onpointercancel={cancelDrags} onblur={cancelDrags}
  ondragstart={(e) => { const k = detectExternalDragKind(e.dataTransfer); if (k) activeExtKind = k; }}
  ondragenter={(e) => { winDragDepth += 1; const k = detectExternalDragKind(e.dataTransfer); if (k) activeExtKind = k; }}
  ondragover={(e) => { if (!activeExtKind) { const k = detectExternalDragKind(e.dataTransfer); if (k) activeExtKind = k; } }}
  ondragleave={() => { winDragDepth = Math.max(0, winDragDepth - 1); if (winDragDepth === 0) resetExtDrag(); }}
  ondrop={resetExtDrag} ondragend={resetExtDrag}
  onkeydown={(ev) => handleTimelineKeyDown(ev, studio, { setWorkAreaIn, setWorkAreaOut, markWorkAreaOnSelectedClip, clearWorkArea, fitZoom, zoomAtPlayhead, onEscape: () => { ctxMenu = null; renameModal = null; quickActionsOpen = false; markerModalOpen = false; workScopeOpen = false; shareScopeOpen = null; studio.toolMode = 'pointer'; cancelDrags(); studio.linkPendingClipId = null; } })}
  onclick={() => { ctxMenu = null; quickActionsOpen = false; workScopeOpen = false; shareScopeOpen = null; }}
/>

<section class="studio-timeline" class:expanded-timeline={expandedTimeline} class:compact-headers={timelineViewport.compactTrackHeaders} bind:this={sectionEl} style="height:{resolvedHeightPx}px; --tl-head-w:{headW}px;">
  {#if controlledTimelineHeight === undefined}
    <div class="tl-resize-grip" role="separator" aria-label="Redimensionner" onpointerdown={(e) => { if (e.button === 0) { e.preventDefault(); heightDrag = { startY: e.clientY, startHeight: localHeightPx }; } }}></div>
  {/if}
  <TimelineChronologiesBar {comp} bind:ctxMenu />
  <TimelineToolbar {comp} {fps} bind:pxPerSec {rhythmView} {onLinkButton} {zoomAtPlayhead} {recenterOnPlayhead} {fitZoom} />
  {#if comp && timelineViewport.showOverviewBar}
    <TimelineOverviewBar {comp} allClips={studio.allClips} durationUs={studio.durationUs} playheadUs={studio.playheadUs} {pxPerSec} scrollLeftPx={hScrollLeft} viewportWidthPx={lanesViewportW} {displayedWorkArea} {...overviewBarHandlers} />
  {/if}
  {#if rhythmView && studio.shareSelectionEnabled}<TimelineShareBar {fps} bind:shareScopeOpen />{/if}
  <TimelineWorkAreaBar {comp} bind:workScopeOpen bind:quickActionsOpen bind:markerModalOpen {displayedWorkArea} workAreaDurationUs={wa.durationUs} workAreaFrameCount={wa.frameCount} workAreaScopeLabel={wa.scopeLabel} {hiddenTrackIds} canAnimateStill={wa.canAnimateStill} canFindBroll={wa.canFindBroll} canCutAudio={wa.canCutAudio} canSubrender={wa.canSubrender} {workAreaIncludesTrack} {clearWorkArea} />

  {#if !comp}<div class="empty-box" style="margin:12px;">Timeline prête — créez un montage ou déposez un média.</div>{:else}
    <TimelineRuler {comp} {visibleTrackCount} {totalTrackCount} hiddenEmptyTrackCount={emptyHiddenTrackIds.size} onRevealEmptyTracks={() => timelineViewport.setHideEmptyTracks(false)} {laneWidthPx} {pxPerSec} bind:rulerViewportEl bind:scrubbingPlayhead bind:suppressRulerClick bind:workHandleDrag bind:workTranslateDrag bind:ctxMenu bind:rulerHover {displayedWorkArea} {rulerTicks} {seekFromPointer} {updateRulerHover} {clientXToUs} dragActive={Boolean(clipDrag)} />

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="tl-tracks-scroll" bind:this={tracksScrollEl} onscroll={syncHScroll} ondragover={(e) => autoScrollTracksOnDragOver(e, createTrackDropActive, tracksScrollEl)} ondragleave={(e) => { if (e.currentTarget === e.target) externalDrop = null; }}>
      <div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {laneWidthPx}px);">
        <TimelineTrackHeaders {comp} {hiddenTrackIds} showSoloControls={motionMode} {rowHeightPx} bind:selectedTrackId bind:ctxMenu bind:renameModal {createTrackDropActive} {createTrackDropArmed} {nextTrackLabel} />
        <TimelineTracksArea
          {comp} {hiddenTrackIds} {rowHeightPx} {laneWidthPx} {pxPerSec} {fps} {disabledSet} {mutedSourceSet} {linkedClipIds}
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

<TimelineContextMenu bind:ctxMenu {disabledSet} {mutedSourceSet} {linkedClipIds} onRename={(n) => (renameModal = n)} onMarkWorkAreaOnSelectedClip={markWorkAreaOnSelectedClip} /><TimelineModals bind:markerModalOpen bind:renameModal />
