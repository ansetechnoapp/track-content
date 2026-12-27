<script lang="ts">
  import '../../../styles/timeline-canvas-profiles.css';
  import Icon from '../../Icon.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import StudioChronologiesStrip from '../timeline/StudioChronologiesStrip.svelte';
  import UnifiedTimelineToolbar from '../timeline/UnifiedTimelineToolbar.svelte';
  import UnifiedTimelineRuler from '../timeline/UnifiedTimelineRuler.svelte';
  import TimelineCanvasSurface from '../timeline/TimelineCanvasSurface.svelte';
  import { studioSelectionSync } from '../../../lib/studio/studioSelectionSync.svelte';
  import { handleCanvasTimelineWheel, observeTimelineHeadWidth, observeTimelineViewportSize } from '../timeline/timelineCanvasWheel';
  import { computeMajorStepSec } from '../timeline/timelineHelpers';
  import { getCachedWaveform, requestAudioWaveform } from '../timeline/timelineMediaVisuals';
  import { attachNonPassiveWheel } from '../../../lib/timelineWheel';
  import { timelineViewport, TIMELINE_MIN_PX_PER_SEC, TIMELINE_MAX_PX_PER_SEC } from '../../../lib/studio/timelineViewport.svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { visuals } from '../../../lib/visualsStore.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';
  import VisualsTimelineHeaders from './VisualsTimelineHeaders.svelte';
  import { computeVisualsTimelineEndUs, findVoiceTrackAndClips, isAudioOnlyTrack, resolveDefaultTransferTrackId, snapVisualsUs } from './visualsTimelineHelpers';
  import {
    VIS_DRAG_MIME, buildVisualsCanvasTracks, commitVisualsDrag, handleVisualsCanvasDrop,
    handleVisualsCanvasSelect, startVisualsDragFromHit, stepVisualsDrag, type TimedPassage, type VisualsDragState,
  } from './visualsTimelineAdapter';

  let rootEl = $state<HTMLElement | null>(null);
  let rawHeadWidth = $state(172);
  const headWidth = $derived(timelineViewport.compactTrackHeaders ? 104 : rawHeadWidth);
  let scrollEl = $state<HTMLDivElement | null>(null);
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let scrollLeft = $state(0);
  let scrollTop = $state(0);
  let viewportW = $state(820);
  let viewportH = $state(240);
  let dragging = $state<VisualsDragState | null>(null);
  let snapGuideUs = $state<number | null>(null);
  let ctxMenu = $state<{ x: number; y: number; placementId: string } | null>(null);
  let waveformMap = $state<Record<string, number[]>>({});

  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const px = $derived(timelineViewport.pxPerSec);
  const passages = $derived(visuals.state?.document.passages ?? []);
  const timedPassages = $derived(passages.filter((p): p is TimedPassage => p.start_us !== null && p.end_us !== null && p.end_us > p.start_us));
  const placements = $derived(visuals.state?.document.placements ?? []);
  const candidates = $derived(visuals.state?.document.candidates ?? []);
  const tracks = $derived(comp?.tracks ?? []);
  const voiceInfo = $derived(findVoiceTrackAndClips(comp));
  const timelineEndUs = $derived(computeVisualsTimelineEndUs(passages, placements, studio.durationUs));
  const totalSecs = $derived(Math.max(24, Math.ceil(timelineEndUs / 1_000_000)));
  const laneWidthPx = $derived(Math.max(820, Math.ceil(totalSecs * px)));
  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, px)));
  const visibleRowsCount = $derived((visuals.preparationExpanded ? 3 : 1) + tracks.length);
  const totalH = $derived((visuals.preparationExpanded ? 118 : 0) + tracks.length * 36);
  const targetTrackName = $derived(tracks.find((t) => t.track_id === visuals.targetTrackId)?.name ?? 'Montage');
  const canvasTracks = $derived(buildVisualsCanvasTracks({ comp, allClips: studio.allClips, selectedClipIds: studio.selectedClipIds, preparationExpanded: visuals.preparationExpanded, scriptTrackLocked: visuals.scriptTrackLocked, scriptTrackVisible: visuals.scriptTrackVisible, researchTrackLocked: visuals.researchTrackLocked, researchTrackVisible: visuals.researchTrackVisible, selectedPassageId: visuals.selectedPassageId, selectedPlacementId: visuals.selectedPlacementId, timedPassages, placements, candidates, voiceInfo, waveformMap, dragging }));

  let restored = false;
  $effect(() => { if (scrollEl && !restored) { restored = true; if (timelineViewport.scrollLeft > 0) { scrollEl.scrollLeft = timelineViewport.scrollLeft; syncScroll(); } } });
  $effect(() => timelineViewport.registerCanvasTracks(scrollEl, () => headWidth, syncScroll, () => canvasTracks));
  $effect(() => observeTimelineHeadWidth(rootEl, (w) => (rawHeadWidth = w)));
  $effect(() => observeTimelineViewportSize(scrollEl, () => headWidth, (w, h) => { viewportW = w; viewportH = h; }));
  $effect(() => attachNonPassiveWheel(scrollEl, (e) => handleCanvasTimelineWheel(e, scrollEl, headWidth, syncScroll)));
  $effect(() => {
    const queue: Array<{ path: string; durationUs: number }> = [];
    for (const vc of voiceInfo.clips) {
      if (vc.path) queue.push({ path: vc.path, durationUs: vc.durationUs });
    }
    for (const ac of comp?.audio_clips ?? []) {
      const asset = comp?.assets.find((a) => a.asset_id === ac.asset_id);
      if (asset?.path) queue.push({ path: asset.path, durationUs: asset.duration_us || ac.duration_us });
    }
    for (const item of queue) {
      const c = getCachedWaveform(item.path);
      if (c && !waveformMap[item.path]) waveformMap = { ...waveformMap, [item.path]: c };
      else if (!c) requestAudioWaveform(item.path, bridge.mediaUrl(item.path), (p, peaks) => { waveformMap = { ...waveformMap, [p]: peaks }; }, item.durationUs);
    }
  });

  function snap(rawUs: number, ip?: string, is?: string): number {
    const res = snapVisualsUs(rawUs, { enabled: studio.autoSnap, pxPerSec: px, fps, playheadUs: studio.playheadUs, passages, placements, ignorePlacementId: ip, ignorePassageId: is });
    snapGuideUs = res.guideUs;
    return res.us;
  }
  function syncScroll(): void {
    if (!scrollEl) return;
    scrollLeft = scrollEl.scrollLeft; scrollTop = scrollEl.scrollTop;
    if (rulerViewportEl) rulerViewportEl.scrollLeft = scrollLeft;
    timelineViewport.setScrollLeft(scrollLeft);
  }
  function isTransferable(t: (typeof tracks)[number]): boolean { return !t.locked && !isAudioOnlyTrack(comp, t); }
</script>

<svelte:window onclick={() => (ctxMenu = null)} onkeydown={(e) => { if (e.key === 'Escape') ctxMenu = null; }} />

<section class="studio-timeline is-fill vt-root" class:compact-headers={timelineViewport.compactTrackHeaders} bind:this={rootEl} style="--tl-head-w:{headWidth}px;">
  <StudioChronologiesStrip summary={comp ? `Montage · ${comp.name} · ${tracks.length} piste(s)` : undefined} />
  <UnifiedTimelineToolbar
    {comp} {fps} durationUs={timelineEndUs}
    canSplit={Boolean(studio.selectedClipId || visuals.selectedPlacementId)}
    canDelete={Boolean(studio.selectedClipId || visuals.selectedPlacementId)}
    canRippleDelete={Boolean(studio.selectedClipId)}
    onSplit={() => (studio.selectedClipId ? void studio.splitAtPlayhead() : void visuals.splitSelectedPlacement(studio.playheadUs))}
    onDelete={() => (studio.selectedClipId ? void studio.deleteSelectedClip(false) : void visuals.deleteSelectedPlacement())}
    onRippleDelete={() => void studio.deleteSelectedClip(true)}
    showPreviewAxis={false} zoomValue={px} zoomMin={TIMELINE_MIN_PX_PER_SEC} zoomMax={TIMELINE_MAX_PX_PER_SEC}
    zoomLabel={`${Math.round((px / 48) * 100)} %`}
    onZoomOut={() => timelineViewport.setPxPerSec(px / 1.25)} onZoomIn={() => timelineViewport.setPxPerSec(px * 1.25)}
    onZoomChange={(n) => timelineViewport.setPxPerSec(n)}
    onFit={() => { timelineViewport.fitDuration(timelineEndUs, Math.max(360, viewportW)); if (scrollEl) { scrollEl.scrollLeft = 0; syncScroll(); } }}
  >
    {#snippet contextualIsland()}
      <button type="button" class="tl-tool-btn icon-only" class:active={visuals.preparationExpanded} use:tooltip={{ label: visuals.preparationExpanded ? 'Replier préparation' : 'Déplier préparation' }} onclick={() => (visuals.preparationExpanded = !visuals.preparationExpanded)}><Icon name="layers" size={13} /></button>
      <select class="tl-context-select" aria-label="Piste cible" bind:value={visuals.targetTrackId}>
        {#each tracks as track (track.track_id)}
          <option value={track.track_id} disabled={!isTransferable(track)}>{track.name}{isAudioOnlyTrack(comp, track) ? ' (audio)' : ''}{track.locked ? ' (verrouillée)' : ''}</option>
        {/each}
      </select>
      <button type="button" class="tl-tool-btn accent-pill" disabled={visuals.busy || placements.length === 0 || !visuals.targetTrackId} use:tooltip={{ label: `Transférer vers « ${targetTrackName} »` }} onclick={() => void visuals.batchTransfer(visuals.targetTrackId || resolveDefaultTransferTrackId(comp))}><Icon name="transferTrack" size={13} /><span class="tl-tool-count mono">{placements.length}</span></button>
    {/snippet}
  </UnifiedTimelineToolbar>

  <UnifiedTimelineRuler cornerLabel={`Pistes (${visibleRowsCount})`} {laneWidthPx} pxPerSec={px} {fps} {totalSecs} playheadUs={studio.playheadUs} markers={comp?.timeline_markers ?? []} bind:rulerViewportEl dragActive={Boolean(dragging)} onSeek={(us) => studio.seek(us)} onDeleteMarker={(id) => void studio.deleteMarker(id)} snapUs={(raw, bypass) => (bypass ? raw : snap(raw))} />

  {#if !visuals.preparationExpanded}
    <button type="button" class="vt-prep-collapsed" onclick={() => (visuals.preparationExpanded = true)}>▸ Préparation · {passages.length} passages · {placements.length} placements · Déplier</button>
  {/if}

  <div class="tl-tracks-scroll vt-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={scrollEl} onscroll={syncScroll}>
    <div class="tl-tracks-canvas vt-body" style={`width:calc(var(--tl-head-w, 172px) + ${laneWidthPx}px); min-height:${totalH}px;`}>
      <VisualsTimelineHeaders {comp} passagesCount={passages.length} placementsCount={placements.length} {voiceInfo} />
      <div class="tl-lanes-wrap" style={`width:${laneWidthPx}px; min-height:${totalH}px;`}>
        <div class="tl-canvas-host" style={`left:var(--tl-head-w, 172px); width:${viewportW}px; height:${Math.min(viewportH, Math.max(totalH, viewportH))}px;`}>
          <TimelineCanvasSurface
            tracks={canvasTracks} pixelsPerSecond={px} scrollLeftPx={scrollLeft} scrollTopPx={scrollTop}
            playheadUs={studio.playheadUs} gridStepSeconds={majorStepSec} snapLineUs={snapGuideUs} splitMode={studio.toolMode === 'split'}
            onSelect={(t, ev) => { ctxMenu = null; handleVisualsCanvasSelect(t, ev, timedPassages, snap, () => (snapGuideUs = null)); }}
            onDragStart={(t, ev) => { if (studio.toolMode === 'split') return; const n = startVisualsDragFromHit({ target: t, clientX: ev.clientX, scriptTrackLocked: visuals.scriptTrackLocked, researchTrackLocked: visuals.researchTrackLocked, timedPassages, placements, tracks, allClips: studio.allClips }); if (n) { studio.setTimelineDragActive(true); dragging = n; } }}
            onDragMove={(_t, ev) => { if (!dragging) return; if (app.activeProject.projectId) workspaceLeases.touchHumanActivity(app.activeProject.projectId, dragging.kind === 'clip' ? 'timeline_all' : 'visuals', dragging.kind === 'clip' ? (studio.activeCompId || '*') : (app.activeProject.projectId || '*')); dragging = stepVisualsDrag(dragging, ev.clientX, px, snap); }}
            onDragEnd={() => { snapGuideUs = null; studio.setTimelineDragActive(false); const d = dragging; dragging = null; commitVisualsDrag(d); }}
            onDragCancel={() => { snapGuideUs = null; dragging = null; studio.setTimelineDragActive(false); }} revealHalo={studioSelectionSync.revealHalo}
            onContextMenu={(t, ev) => { if (t?.clipId && t.trackId === '__prep_research__') { visuals.selectPlacement(t.clipId); ctxMenu = { x: ev.clientX, y: ev.clientY, placementId: t.clipId }; } }}
            onDragOverMedia={(_t, e) => { if (e.dataTransfer?.types.includes(VIS_DRAG_MIME)) e.preventDefault(); }}
            onDropMedia={(t, ev) => handleVisualsCanvasDrop(t, ev, timedPassages, tracks, snap, () => (snapGuideUs = null))}
          />
        </div>
      </div>
    </div>
  </div>
</section>

{#if ctxMenu}
  {@const menuPl = placements.find((p) => p.placement_id === ctxMenu?.placementId)}
  {#if menuPl}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="tl-ctx-menu" style={`left:${ctxMenu.x}px; top:${ctxMenu.y}px;`} onclick={(e) => e.stopPropagation()}>
      <button type="button" class="tl-ctx-item" onclick={() => { void visuals.apply([{ op: 'set_placement_review_state', placement_id: menuPl.placement_id, review_state: 'approved' }]); ctxMenu = null; }}>Valider</button>
      <button type="button" class="tl-ctx-item" onclick={() => { void visuals.apply([{ op: 'set_placement_review_state', placement_id: menuPl.placement_id, review_state: 'reserved' }]); ctxMenu = null; }}>Mettre en réserve</button>
      <button type="button" class="tl-ctx-item" onclick={() => { visuals.selectPlacement(menuPl.placement_id); void visuals.splitSelectedPlacement(studio.playheadUs); ctxMenu = null; }}>Scinder</button>
      <button type="button" class="tl-ctx-item" onclick={() => { void visuals.transfer(menuPl.placement_id, visuals.targetTrackId || resolveDefaultTransferTrackId(comp)); ctxMenu = null; }}>Transférer vers « {targetTrackName} »</button>
      <div class="tl-ctx-sep"></div>
      <button type="button" class="tl-ctx-item danger" onclick={() => { visuals.selectPlacement(menuPl.placement_id); void visuals.deleteSelectedPlacement(); ctxMenu = null; }}>Supprimer</button>
    </div>
  {/if}
{/if}
