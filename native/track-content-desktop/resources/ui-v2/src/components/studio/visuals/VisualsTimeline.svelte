<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import StudioChronologiesStrip from '../timeline/StudioChronologiesStrip.svelte';
  import UnifiedTimelineToolbar from '../timeline/UnifiedTimelineToolbar.svelte';
  import UnifiedTimelineRuler from '../timeline/UnifiedTimelineRuler.svelte';
  import { buildRulerTicks, computeMajorStepSec, computeTimelineHeadWidth } from '../timeline/timelineHelpers';
  import { buildWaveformPath, getCachedWaveform, requestAudioWaveform } from '../timeline/timelineMediaVisuals';
  import { attachNonPassiveWheel, computeWheelZoomFactor, isZoomWheelGesture, normalizeWheelDelta } from '../../../lib/timelineWheel';
  import {
    timelineViewport,
    TIMELINE_MIN_PX_PER_SEC,
    TIMELINE_MAX_PX_PER_SEC,
  } from '../../../lib/studio/timelineViewport.svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { visuals } from '../../../lib/visualsStore.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';
  import ZoneLockShield from '../ZoneLockShield.svelte';
  import {
    candidatePreviewUrl,
    computeVisualsTimelineEndUs,
    findVoiceTrackAndClips,
    formatVisualsDeltaSec,
    isAudioOnlyTrack,
    resolveDefaultTransferTrackId,
    snapVisualsUs,
  } from './visualsTimelineHelpers';

  const DRAG_MIME = 'application/x-tc-visual-candidate';

  type DragState =
    | { kind: 'passage'; id: string; mode: 'move' | 'trim-left' | 'trim-right'; startX: number; origStart: number; origEnd: number; previewStart: number; previewEnd: number }
    | { kind: 'placement'; id: string; mode: 'move' | 'trim-left' | 'trim-right'; startX: number; origStart: number; origEnd: number; origSourceIn: number; previewStart: number; previewEnd: number; previewSourceIn: number }
    | { kind: 'clip'; id: string; mode: 'move' | 'trim-left' | 'trim-right'; startX: number; origStart: number; origDuration: number; previewStart: number; previewDuration: number };

  let rootEl = $state<HTMLElement | null>(null);
  let headWidth = $state(172);
  let scrollEl = $state<HTMLDivElement | null>(null);
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let dragging = $state<DragState | null>(null);
  let snapGuideUs = $state<number | null>(null);
  let dropPreview = $state<{ track: 'research' | string; us: number; passageId: string | null; label: string } | null>(null);
  let ctxMenu = $state<{ x: number; y: number; placementId: string } | null>(null);
  let waveformMap = $state<Record<string, number[]>>({});

  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const pxPerSec = $derived(timelineViewport.pxPerSec);
  let visScrollRestored = false;
  $effect(() => {
    if (scrollEl && !visScrollRestored) {
      visScrollRestored = true;
      if (timelineViewport.scrollLeft > 0) {
        scrollEl.scrollLeft = timelineViewport.scrollLeft;
        syncRulerScroll();
      }
    }
  });
  const passages = $derived(visuals.state?.document.passages ?? []);
  const timedPassages = $derived(
    passages.filter(
      (p): p is typeof p & { start_us: number; end_us: number } =>
        p.start_us !== null && p.end_us !== null && p.end_us > p.start_us,
    ),
  );
  const placements = $derived(visuals.state?.document.placements ?? []);
  const candidates = $derived(visuals.state?.document.candidates ?? []);
  const tracks = $derived(comp?.tracks ?? []);
  const voiceInfo = $derived(findVoiceTrackAndClips(comp));
  const timelineEndUs = $derived(computeVisualsTimelineEndUs(passages, placements, studio.durationUs));
  const totalSecs = $derived(Math.max(24, Math.ceil(timelineEndUs / 1_000_000)));
  const laneWidthPx = $derived(Math.max(820, Math.ceil(totalSecs * pxPerSec)));
  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, pxPerSec)));
  const gridTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec).filter((t) => t.sec > 0));

  $effect(() => {
    if (!rootEl) return;
    headWidth = computeTimelineHeadWidth(rootEl.clientWidth);
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        headWidth = computeTimelineHeadWidth(entry.contentRect.width);
      }
    });
    ro.observe(rootEl);
    return () => ro.disconnect();
  });
  const visualClipsCount = $derived(studio.allClips.filter((c) => c.kind === 'video' || c.kind === 'image').length);
  const visibleRowsCount = $derived((visuals.preparationExpanded ? 3 : 1) + tracks.length);
  const chronologySummary = $derived(
    comp ? `Montage · ${comp.name} · ${visualClipsCount} clip(s) visuel(s) · ${tracks.length} piste(s)` : undefined,
  );
  const targetTrackName = $derived(
    tracks.find((t) => t.track_id === visuals.targetTrackId)?.name ?? 'Montage',
  );

  $effect(() => {
    for (const vc of voiceInfo.clips) {
      if (!vc.path) continue;
      const cached = getCachedWaveform(vc.path);
      if (cached && !waveformMap[vc.path]) {
        waveformMap = { ...waveformMap, [vc.path]: cached };
      } else if (!cached) {
        requestAudioWaveform(vc.path, bridge.mediaUrl(vc.path), (p, peaks) => {
          waveformMap = { ...waveformMap, [p]: peaks };
        });
      }
    }
  });

  function usToPx(us: number): number {
    return (Math.max(0, us) / 1_000_000) * pxPerSec;
  }

  function clientXToUs(clientX: number, el: HTMLElement | null): number {
    if (!el) return 0;
    const rect = el.getBoundingClientRect();
    const x = Math.max(0, clientX - rect.left);
    return Math.round((x / pxPerSec) * 1_000_000);
  }

  function snap(rawUs: number, ignorePlacementId?: string, ignorePassageId?: string): number {
    const res = snapVisualsUs(rawUs, {
      enabled: studio.autoSnap,
      pxPerSec,
      fps,
      playheadUs: studio.playheadUs,
      passages,
      placements,
      ignorePlacementId,
      ignorePassageId,
    });
    snapGuideUs = res.guideUs;
    return res.us;
  }

  function fitZoom(): void {
    const vpWidth = Math.max(360, (scrollEl?.clientWidth ?? 900) - headWidth);
    timelineViewport.fitDuration(timelineEndUs, vpWidth);
    if (scrollEl) {
      scrollEl.scrollLeft = 0;
      syncRulerScroll();
    }
  }

  function syncRulerScroll(): void {
    if (rulerViewportEl && scrollEl) {
      rulerViewportEl.scrollLeft = scrollEl.scrollLeft;
    }
    if (scrollEl) {
      timelineViewport.setScrollLeft(scrollEl.scrollLeft);
    }
  }

  function attachWheel(node: HTMLDivElement) {
    const destroy = attachNonPassiveWheel(node, (e) => {
      if (isZoomWheelGesture(e)) {
        e.preventDefault();
        const factor = computeWheelZoomFactor(e);
        if (factor === 1) return;
        const rect = node.getBoundingClientRect();
        const localX = Math.max(0, e.clientX - rect.left - headWidth);
        const anchorSec = (node.scrollLeft + localX) / pxPerSec;
        const next = timelineViewport.setPxPerSec(pxPerSec * factor);
        node.scrollLeft = Math.max(0, anchorSec * next - localX);
        syncRulerScroll();
      } else if (e.altKey) {
        e.preventDefault();
        node.scrollLeft = Math.max(0, node.scrollLeft + normalizeWheelDelta(e));
        syncRulerScroll();
      }
    });
    return { destroy };
  }

  function candidateById(id: string) {
    return candidates.find((c) => c.candidate_id === id) ?? null;
  }

  function isTransferableTrack(track: (typeof tracks)[number]): boolean {
    return !track.locked && !isAudioOnlyTrack(comp, track);
  }

  function startPassageDrag(e: PointerEvent, p: typeof timedPassages[number]): void {
    if (studio.toolMode === 'split') return;
    if (e.button !== 0 || visuals.scriptTrackLocked) return;
    e.stopPropagation();
    studio.setTimelineDragActive(true);
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'visuals', app.activeProject.projectId || '*');
    }
    visuals.selectPassage(p.passage_id);
    studio.seek(p.start_us);
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const ox = e.clientX - rect.left;
    const mode = ox < 7 ? 'trim-left' : ox > rect.width - 7 ? 'trim-right' : 'move';
    dragging = {
      kind: 'passage',
      id: p.passage_id,
      mode,
      startX: e.clientX,
      origStart: p.start_us,
      origEnd: p.end_us,
      previewStart: p.start_us,
      previewEnd: p.end_us,
    };
  }

  function startPlacementDrag(e: PointerEvent, pl: typeof placements[number]): void {
    if (e.button !== 0 || visuals.researchTrackLocked) return;
    e.stopPropagation();
    visuals.selectPlacement(pl.placement_id);
    if (studio.toolMode === 'split') {
      const parentRect = (e.currentTarget as HTMLElement).parentElement?.getBoundingClientRect();
      const x = parentRect ? Math.max(0, e.clientX - parentRect.left) : 0;
      const rawUs = Math.round((x / pxPerSec) * 1_000_000);
      const clickedUs = e.ctrlKey ? rawUs : snap(rawUs);
      snapGuideUs = null;
      void visuals.splitSelectedPlacement(clickedUs);
      return;
    }
    studio.setTimelineDragActive(true);
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'visuals', app.activeProject.projectId || '*');
    }
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const ox = e.clientX - rect.left;
    const mode = ox < 7 ? 'trim-left' : ox > rect.width - 7 ? 'trim-right' : 'move';
    dragging = {
      kind: 'placement',
      id: pl.placement_id,
      mode,
      startX: e.clientX,
      origStart: pl.start_us,
      origEnd: pl.end_us,
      origSourceIn: pl.source_in_us,
      previewStart: pl.start_us,
      previewEnd: pl.end_us,
      previewSourceIn: pl.source_in_us,
    };
  }

  function startClipDrag(e: PointerEvent, clipId: string, startUs: number, durationUs: number, locked: boolean): void {
    if (e.button !== 0 || locked) return;
    e.stopPropagation();
    visuals.selectedPlacementId = null;
    studio.selectClip(clipId, false);
    if (studio.toolMode === 'split') {
      const parentRect = (e.currentTarget as HTMLElement).parentElement?.getBoundingClientRect();
      const x = parentRect ? Math.max(0, e.clientX - parentRect.left) : 0;
      const rawUs = Math.round((x / pxPerSec) * 1_000_000);
      const clickedUs = e.ctrlKey ? rawUs : snap(rawUs);
      snapGuideUs = null;
      void studio.splitClipAtTime(clipId, clickedUs);
      return;
    }
    studio.setTimelineDragActive(true);
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
    }
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const ox = e.clientX - rect.left;
    const mode = ox < 7 ? 'trim-left' : ox > rect.width - 7 ? 'trim-right' : 'move';
    dragging = {
      kind: 'clip',
      id: clipId,
      mode,
      startX: e.clientX,
      origStart: startUs,
      origDuration: durationUs,
      previewStart: startUs,
      previewDuration: durationUs,
    };
  }

  function handleWindowMove(e: PointerEvent): void {
    if (!dragging) return;
    if (app.activeProject.projectId) {
      if (dragging.kind === 'clip') {
        workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
      } else {
        workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'visuals', app.activeProject.projectId || '*');
      }
    }
    const deltaUs = Math.round(((e.clientX - dragging.startX) / pxPerSec) * 1_000_000);
    if (dragging.kind === 'passage') {
      const span = dragging.origEnd - dragging.origStart;
      if (dragging.mode === 'move') {
        const s = snap(Math.max(0, dragging.origStart + deltaUs), undefined, dragging.id);
        dragging = { ...dragging, previewStart: s, previewEnd: s + span };
      } else if (dragging.mode === 'trim-left') {
        const s = Math.min(dragging.origEnd - 100_000, snap(Math.max(0, dragging.origStart + deltaUs), undefined, dragging.id));
        dragging = { ...dragging, previewStart: s };
      } else {
        const end = Math.max(dragging.origStart + 100_000, snap(dragging.origEnd + deltaUs, undefined, dragging.id));
        dragging = { ...dragging, previewEnd: end };
      }
    } else if (dragging.kind === 'placement') {
      const span = dragging.origEnd - dragging.origStart;
      if (dragging.mode === 'move') {
        const s = snap(Math.max(0, dragging.origStart + deltaUs), dragging.id);
        dragging = { ...dragging, previewStart: s, previewEnd: s + span };
      } else if (dragging.mode === 'trim-left') {
        const s = Math.min(dragging.origEnd - 100_000, snap(Math.max(0, dragging.origStart + deltaUs), dragging.id));
        const shift = s - dragging.origStart;
        dragging = { ...dragging, previewStart: s, previewSourceIn: Math.max(0, dragging.origSourceIn + shift) };
      } else {
        const end = Math.max(dragging.origStart + 100_000, snap(dragging.origEnd + deltaUs, dragging.id));
        dragging = { ...dragging, previewEnd: end };
      }
    } else if (dragging.kind === 'clip') {
      if (dragging.mode === 'move') {
        const s = snap(Math.max(0, dragging.origStart + deltaUs));
        dragging = { ...dragging, previewStart: s };
      } else if (dragging.mode === 'trim-left') {
        const maxS = dragging.origStart + dragging.origDuration - 100_000;
        const s = Math.min(maxS, snap(Math.max(0, dragging.origStart + deltaUs)));
        dragging = { ...dragging, previewStart: s, previewDuration: dragging.origDuration + (dragging.origStart - s) };
      } else {
        const end = Math.max(dragging.origStart + 100_000, snap(dragging.origStart + dragging.origDuration + deltaUs));
        dragging = { ...dragging, previewDuration: end - dragging.origStart };
      }
    }
  }

  function handleWindowCancel(): void {
    snapGuideUs = null;
    dragging = null;
    studio.setTimelineDragActive(false);
  }

  function handleWindowUp(): void {
    snapGuideUs = null;
    studio.setTimelineDragActive(false);
    if (!dragging) return;
    const d = dragging;
    dragging = null;
    if (d.kind === 'passage' && (d.previewStart !== d.origStart || d.previewEnd !== d.origEnd)) {
      void visuals.apply([{ op: 'set_passage_timing', passage_id: d.id, start_us: d.previewStart, end_us: d.previewEnd }]);
    } else if (d.kind === 'placement' && (d.previewStart !== d.origStart || d.previewEnd !== d.origEnd)) {
      void visuals.apply([{
        op: 'set_placement_bounds',
        placement_id: d.id,
        start_us: d.previewStart,
        end_us: d.previewEnd,
        source_in_us: d.previewSourceIn,
      }]);
    } else if (d.kind === 'clip' && (d.previewStart !== d.origStart || d.previewDuration !== d.origDuration)) {
      void studio.moveOrTrimClip(d.id, { startUs: d.previewStart, durationUs: d.previewDuration });
    }
  }

  function parseCandidateDrag(e: DragEvent): { candidateId: string; label: string; kind: string; localPath: string } | null {
    const raw = e.dataTransfer?.getData(DRAG_MIME);
    if (!raw) return null;
    try {
      return JSON.parse(raw);
    } catch {
      return null;
    }
  }

  function onResearchDrop(e: DragEvent): void {
    e.preventDefault();
    const lane = e.currentTarget as HTMLElement;
    const payload = parseCandidateDrag(e);
    dropPreview = null;
    if (!payload) return;
    const us = snap(clientXToUs(e.clientX, lane));
    snapGuideUs = null;
    const hitPassage = timedPassages.find((p) => us >= p.start_us && us <= p.end_us);
    if (hitPassage) {
      void visuals.apply([{
        op: 'create_placement_from_passage',
        passage_id: hitPassage.passage_id,
        candidate_id: payload.candidateId,
        start_us: hitPassage.start_us,
        end_us: hitPassage.end_us,
      }]);
    } else {
      void visuals.apply([{
        op: 'create_free_placement',
        candidate_id: payload.candidateId,
        start_us: us,
        end_us: us + 3_000_000,
      }]);
    }
  }

  function onTrackDrop(e: DragEvent, trackId: string, locked: boolean): void {
    e.preventDefault();
    const lane = e.currentTarget as HTMLElement;
    const payload = parseCandidateDrag(e);
    dropPreview = null;
    snapGuideUs = null;
    if (!payload || locked || !payload.localPath) return;
    const us = snap(clientXToUs(e.clientX, lane));
    const kind = payload.kind === 'video' ? 'video' : 'image';
    void studio.insertMediaAsset({ sourcePath: payload.localPath, kind, startUs: us, trackId });
  }
</script>

<svelte:window
  onpointermove={handleWindowMove}
  onpointerup={handleWindowUp}
  onpointercancel={handleWindowCancel}
  onblur={handleWindowCancel}
  onclick={() => (ctxMenu = null)}
  onkeydown={(e) => {
    if (e.key === 'Escape') ctxMenu = null;
  }}
/>

<section class="studio-timeline is-fill vt-root" bind:this={rootEl} style="--tl-head-w:{headWidth}px;">
  <StudioChronologiesStrip summary={chronologySummary} />

  <UnifiedTimelineToolbar
    {comp}
    {fps}
    durationUs={timelineEndUs}
    canSplit={Boolean(studio.selectedClipId || visuals.selectedPlacementId)}
    canDelete={Boolean(studio.selectedClipId || visuals.selectedPlacementId)}
    canRippleDelete={Boolean(studio.selectedClipId)}
    onSplit={() => {
      if (studio.selectedClipId) void studio.splitAtPlayhead();
      else void visuals.splitSelectedPlacement(studio.playheadUs);
    }}
    onDelete={() => {
      if (studio.selectedClipId) void studio.deleteSelectedClip(false);
      else void visuals.deleteSelectedPlacement();
    }}
    onRippleDelete={() => void studio.deleteSelectedClip(true)}
    showPreviewAxis={false}
    zoomValue={pxPerSec}
    zoomMin={TIMELINE_MIN_PX_PER_SEC}
    zoomMax={TIMELINE_MAX_PX_PER_SEC}
    zoomLabel={`${Math.round((pxPerSec / 48) * 100)} %`}
    onZoomOut={() => timelineViewport.setPxPerSec(pxPerSec / 1.25)}
    onZoomIn={() => timelineViewport.setPxPerSec(pxPerSec * 1.25)}
    onZoomChange={(next) => timelineViewport.setPxPerSec(next)}
    onFit={fitZoom}
  >
    {#snippet contextualIsland()}
      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={visuals.preparationExpanded}
        use:tooltip={{
          label: visuals.preparationExpanded ? 'Replier les pistes de préparation' : 'Déplier les pistes de préparation',
          detail: `${passages.length} passages · ${placements.length} placements`,
        }}
        onclick={() => {
          visuals.preparationExpanded = !visuals.preparationExpanded;
        }}
      >
        <Icon name="layers" size={13} />
      </button>
      <select
        class="tl-context-select"
        aria-label="Piste cible de transfert"
        use:tooltip={{
          label: 'Piste cible de transfert',
          detail: `Cible actuelle : ${targetTrackName}`,
        }}
        bind:value={visuals.targetTrackId}
      >
        {#each tracks as track (track.track_id)}
          <option value={track.track_id} disabled={!isTransferableTrack(track)}>
            {track.name}{isAudioOnlyTrack(comp, track) ? ' (audio)' : ''}{track.locked ? ' (verrouillée)' : ''}
          </option>
        {/each}
      </select>
      <button
        type="button"
        class="tl-tool-btn accent-pill"
        disabled={visuals.busy || placements.length === 0 || !visuals.targetTrackId}
        use:tooltip={{
          label: `Tout transférer vers « ${targetTrackName} »`,
          detail: `${placements.length} placement(s) en attente`,
        }}
        onclick={() => void visuals.batchTransfer(visuals.targetTrackId || resolveDefaultTransferTrackId(comp))}
      >
        <Icon name="transferTrack" size={13} />
        <span class="tl-tool-count mono">{placements.length}</span>
      </button>
    {/snippet}
  </UnifiedTimelineToolbar>

  <UnifiedTimelineRuler
    cornerLabel={`Pistes (${visibleRowsCount})`}
    {laneWidthPx}
    {pxPerSec}
    {fps}
    {totalSecs}
    playheadUs={studio.playheadUs}
    markers={comp?.timeline_markers ?? []}
    bind:rulerViewportEl
    dragActive={Boolean(dragging)}
    onSeek={(us) => studio.seek(us)}
    onDeleteMarker={(id) => void studio.deleteMarker(id)}
    snapUs={(raw, bypass) => (bypass ? raw : snap(raw))}
  />

  <div class="tl-tracks-scroll vt-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={scrollEl} onscroll={syncRulerScroll} use:attachWheel>
    <div class="vt-body" style={`width:calc(var(--tl-head-w, 172px) + ${laneWidthPx}px);`}>
      {#each gridTicks as t (t.sec)}
        <div class="tl-gridline" style={`left:calc(var(--tl-head-w, 172px) + ${t.sec * pxPerSec}px);`}></div>
      {/each}
      <div class="tl-playhead" style={`left:calc(var(--tl-head-w, 172px) + ${usToPx(studio.playheadUs)}px);`}></div>
      {#if snapGuideUs !== null}
        <div class="tl-snap-guide" style={`left:calc(var(--tl-head-w, 172px) + ${usToPx(snapGuideUs)}px); z-index:13;`}></div>
      {/if}

      {#if !visuals.preparationExpanded}
        <button type="button" class="vt-prep-collapsed" onclick={() => (visuals.preparationExpanded = true)}>
          ▸ Préparation · {passages.length} passages · {placements.length} placements · Déplier
        </button>
      {:else}
        <div class="vt-prep-group" style="position:relative;">
          <ZoneLockShield
            projectId={app.activeProject.projectId}
            scope="visuals"
            resourceId={app.activeProject.projectId || '*'}
            zoneLabel="Préparation Visuels"
          />
          <!-- 1. Script / Passages -->
        <div class="vt-row" style="height:38px;">
          <div class="vt-head">
            <span class="vt-name">Script / Passages</span>
            <span class="vt-count">{passages.length}</span>
            <div class="tl-track-actions">
              <button type="button" class="icon-btn" class:active={visuals.scriptTrackLocked} use:tooltip={{ label: visuals.scriptTrackLocked ? 'Déverrouiller' : 'Verrouiller' }} onclick={() => (visuals.scriptTrackLocked = !visuals.scriptTrackLocked)}>
                <Icon name={visuals.scriptTrackLocked ? 'lock' : 'unlock'} size={11} />
              </button>
              <button type="button" class="icon-btn" class:active={!visuals.scriptTrackVisible} use:tooltip={{ label: visuals.scriptTrackVisible ? 'Masquer' : 'Afficher' }} onclick={() => (visuals.scriptTrackVisible = !visuals.scriptTrackVisible)}>
                <Icon name={visuals.scriptTrackVisible ? 'eye' : 'eyeOff'} size={11} />
              </button>
            </div>
          </div>
          <div class="vt-lane" class:is-hidden={!visuals.scriptTrackVisible}>
            {#each timedPassages as p (p.passage_id)}
              {@const activeDrag = dragging?.kind === 'passage' && dragging.id === p.passage_id ? dragging : null}
              {@const sUs = activeDrag ? activeDrag.previewStart : p.start_us}
              {@const eUs = activeDrag ? activeDrag.previewEnd : p.end_us}
              {@const illustrated = placements.some((pl) => pl.passage_ids.includes(p.passage_id))}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="vt-block vt-passage"
                class:illustrated
                class:unillustrated={!illustrated}
                class:selected={visuals.selectedPassageId === p.passage_id}
                style={`left:${usToPx(sUs)}px; width:${Math.max(24, usToPx(eUs - sUs))}px;`}
                title={p.text}
                onpointerdown={(e) => startPassageDrag(e, p)}
                ondragover={(e) => {
                  if (e.dataTransfer?.types.includes(DRAG_MIME)) e.preventDefault();
                }}
                ondrop={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  const payload = parseCandidateDrag(e);
                  if (!payload) return;
                  void visuals.apply([{
                    op: 'create_placement_from_passage',
                    passage_id: p.passage_id,
                    candidate_id: payload.candidateId,
                    start_us: p.start_us,
                    end_us: p.end_us,
                  }]);
                }}
              >
                <span class="vt-dot"></span>
                <span class="vt-lbl">{p.text}</span>
              </div>
            {/each}
          </div>
        </div>

        <!-- 2. Voix · Waveform -->
        <div class="vt-row" style="height:38px;">
          <div class="vt-head">
            <span class="vt-name">Voix · Waveform</span>
            {#if voiceInfo.track}
              <div class="tl-track-actions">
                <button type="button" class="icon-btn" class:active={voiceInfo.track.locked} use:tooltip={{ label: voiceInfo.track.locked ? 'Déverrouiller' : 'Verrouiller' }} onclick={() => void studio.toggleTrackField(voiceInfo.track!.track_id, 'locked')}>
                  <Icon name={voiceInfo.track.locked ? 'lock' : 'unlock'} size={11} />
                </button>
                <button type="button" class="icon-btn" class:active={voiceInfo.track.muted} use:tooltip={{ label: voiceInfo.track.muted ? 'Réactiver le son' : 'Muet' }} onclick={() => void studio.toggleTrackField(voiceInfo.track!.track_id, 'muted')}>
                  <Icon name={voiceInfo.track.muted ? 'volumeOff' : 'volume'} size={11} />
                </button>
              </div>
            {/if}
          </div>
          <div class="vt-lane">
            {#each voiceInfo.clips as vc (vc.clipId)}
              {@const peaks = vc.path ? (waveformMap[vc.path] ?? null) : null}
              <div class="vt-block vt-voice" style={`left:${usToPx(vc.startUs)}px; width:${Math.max(20, usToPx(vc.durationUs))}px;`}>
                {#if peaks}
                  <svg class="vt-wave" viewBox={`0 0 ${peaks.length} 30`} preserveAspectRatio="none" aria-hidden="true">
                    <path d={buildWaveformPath(peaks, 30)} />
                  </svg>
                {/if}
                <span class="vt-lbl">{vc.label}</span>
              </div>
            {/each}
          </div>
        </div>

        <!-- 3. Visuels · Recherche -->
        <div class="vt-row" style="height:42px;">
          <div class="vt-head">
            <span class="vt-name">Visuels · Recherche</span>
            <span class="vt-count">{placements.length}</span>
            <div class="tl-track-actions">
              <button type="button" class="icon-btn" class:active={visuals.researchTrackLocked} use:tooltip={{ label: visuals.researchTrackLocked ? 'Déverrouiller' : 'Verrouiller' }} onclick={() => (visuals.researchTrackLocked = !visuals.researchTrackLocked)}>
                <Icon name={visuals.researchTrackLocked ? 'lock' : 'unlock'} size={11} />
              </button>
              <button type="button" class="icon-btn" class:active={!visuals.researchTrackVisible} use:tooltip={{ label: visuals.researchTrackVisible ? 'Masquer' : 'Afficher' }} onclick={() => (visuals.researchTrackVisible = !visuals.researchTrackVisible)}>
                <Icon name={visuals.researchTrackVisible ? 'eye' : 'eyeOff'} size={11} />
              </button>
            </div>
          </div>
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="vt-lane"
            class:is-hidden={!visuals.researchTrackVisible}
            onpointerdown={(e) => {
              if (e.button !== 0 || (e.target as HTMLElement).closest('.vt-block')) return;
              studio.seek(clientXToUs(e.clientX, e.currentTarget as HTMLElement));
              studio.selectClip(null);
              visuals.selectedPlacementId = null;
            }}
            ondragover={(e) => {
              if (!e.dataTransfer?.types.includes(DRAG_MIME)) return;
              e.preventDefault();
              const us = snap(clientXToUs(e.clientX, e.currentTarget as HTMLElement));
              dropPreview = { track: 'research', us, passageId: null, label: 'Déposer ici' };
            }}
            ondragleave={() => (dropPreview = null)}
            ondrop={onResearchDrop}
          >
            {#if dropPreview?.track === 'research'}
              <div class="vt-drop-ghost" style={`left:${usToPx(dropPreview.us)}px; width:${Math.max(32, usToPx(3_000_000))}px;`}></div>
            {/if}
            {#each placements as pl (pl.placement_id)}
              {@const activeDrag = dragging?.kind === 'placement' && dragging.id === pl.placement_id ? dragging : null}
              {@const sUs = activeDrag ? activeDrag.previewStart : pl.start_us}
              {@const eUs = activeDrag ? activeDrag.previewEnd : pl.end_us}
              {@const cand = candidateById(pl.candidate_id)}
              {@const thumb = candidatePreviewUrl(cand, (p) => bridge.mediaUrl(p))}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="vt-block vt-placement state-{pl.review_state}"
                class:selected={visuals.selectedPlacementId === pl.placement_id}
                style={`left:${usToPx(sUs)}px; width:${Math.max(28, usToPx(eUs - sUs))}px;`}
                onpointerdown={(e) => startPlacementDrag(e, pl)}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  visuals.selectPlacement(pl.placement_id);
                  ctxMenu = { x: e.clientX, y: e.clientY, placementId: pl.placement_id };
                }}
              >
                <span class="vt-handle left"></span>
                {#if thumb}
                  <img class="vt-thumb" src={thumb} alt="" draggable="false" />
                {/if}
                <span class="vt-lbl">{cand?.label ?? pl.candidate_id}</span>
                <span class="vt-badge">{pl.review_state === 'approved' ? 'VALIDÉ' : pl.review_state === 'reserved' ? 'RÉSERVÉ' : 'PROPOSÉ'}</span>
                <span class="vt-handle right"></span>
                {#if activeDrag && activeDrag.previewStart !== activeDrag.origStart}
                  <span class="vt-delta mono">Δ {formatVisualsDeltaSec(activeDrag.previewStart - activeDrag.origStart)}</span>
                {/if}
              </div>
            {/each}
          </div>
        </div>
        </div>
      {/if}

      <!-- Pistes réelles du montage actif -->
      {#each tracks as track, tIdx (track.track_id)}
        {@const isTarget = track.track_id === visuals.targetTrackId}
        {@const trackClips = studio.allClips.filter((c) => c.trackId === track.track_id)}
        <div class="vt-row" style="height:36px;">
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
          <div
            class="vt-head"
            class:is-target={isTarget}
            onclick={() => {
              if (isTransferableTrack(track)) {
                visuals.targetTrackId = track.track_id;
              } else {
                app.notify('info', 'Sélectionne une piste vidéo ou image déverrouillée comme cible.');
              }
            }}
          >
            <span class="vt-name">{track.name}</span>
            {#if isTarget}<span class="vt-target-tag">CIBLE</span>{/if}
            <div class="tl-track-actions">
              <button type="button" class="icon-btn" class:active={track.locked} use:tooltip={{ label: track.locked ? 'Déverrouiller' : 'Verrouiller' }} onclick={(e) => { e.stopPropagation(); void studio.toggleTrackField(track.track_id, 'locked'); }}>
                <Icon name={track.locked ? 'lock' : 'unlock'} size={11} />
              </button>
              <button type="button" class="icon-btn" class:active={!track.visible} use:tooltip={{ label: track.visible ? 'Masquer' : 'Afficher' }} onclick={(e) => { e.stopPropagation(); void studio.toggleTrackField(track.track_id, 'visible'); }}>
                <Icon name={track.visible ? 'eye' : 'eyeOff'} size={11} />
              </button>
              <button type="button" class="icon-btn" class:active={track.muted} use:tooltip={{ label: track.muted ? 'Réactiver le son' : 'Muet' }} onclick={(e) => { e.stopPropagation(); void studio.toggleTrackField(track.track_id, 'muted'); }}>
                <Icon name={track.muted ? 'volumeOff' : 'volume'} size={11} />
              </button>
            </div>
          </div>
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="vt-lane"
            class:is-even={tIdx % 2 === 1}
            class:is-hidden={!track.visible}
            onpointerdown={(e) => {
              if (e.button !== 0 || (e.target as HTMLElement).closest('.vt-block')) return;
              studio.seek(clientXToUs(e.clientX, e.currentTarget as HTMLElement));
              studio.selectClip(null);
              visuals.selectedPlacementId = null;
            }}
            ondragover={(e) => {
              if (!track.locked && e.dataTransfer?.types.includes(DRAG_MIME)) e.preventDefault();
            }}
            ondrop={(e) => onTrackDrop(e, track.track_id, track.locked)}
          >
            {#each trackClips as c (c.clipId)}
              {@const activeDrag = dragging?.kind === 'clip' && dragging.id === c.clipId ? dragging : null}
              {@const sUs = activeDrag ? activeDrag.previewStart : c.startUs}
              {@const dUs = activeDrag ? activeDrag.previewDuration : c.durationUs}
              {@const asset = c.assetId ? comp?.assets?.find((a) => a.asset_id === c.assetId) : null}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="vt-block tl-clip {c.kind}"
                class:selected={studio.selectedClipIds.includes(c.clipId)}
                style={`left:${usToPx(sUs)}px; width:${Math.max(20, usToPx(dUs))}px;`}
                onpointerdown={(e) => startClipDrag(e, c.clipId, c.startUs, c.durationUs, track.locked)}
              >
                <span class="tl-clip-head" aria-hidden="true"></span>
                {#if c.kind === 'image' && asset?.path}
                  <div class="tl-clip-thumbs" style={`background-image:url("${bridge.mediaUrl(asset.path, asset.sha256 ? asset.sha256.slice(0, 12) : comp?.revision)}");`}></div>
                {/if}
                <span class="tl-clip-body"><span class="vt-lbl">{c.label}</span></span>
              </div>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  </div>
</section>

{#if ctxMenu}
  {@const menuPl = placements.find((p) => p.placement_id === ctxMenu?.placementId)}
  {#if menuPl}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="tl-ctx-menu" style={`left:${ctxMenu.x}px; top:${ctxMenu.y}px;`} onclick={(e) => e.stopPropagation()}>
      <button type="button" class="tl-ctx-item" onclick={() => { void visuals.apply([{ op: 'set_placement_review_state', placement_id: menuPl.placement_id, review_state: 'approved' }]); ctxMenu = null; }}>
        Valider ce placement
      </button>
      <button type="button" class="tl-ctx-item" onclick={() => { void visuals.apply([{ op: 'set_placement_review_state', placement_id: menuPl.placement_id, review_state: 'reserved' }]); ctxMenu = null; }}>
        Mettre en réserve
      </button>
      <button type="button" class="tl-ctx-item" onclick={() => { visuals.selectPlacement(menuPl.placement_id); void visuals.splitSelectedPlacement(studio.playheadUs); ctxMenu = null; }}>
        Scinder au curseur
      </button>
      <button type="button" class="tl-ctx-item" onclick={() => { void visuals.transfer(menuPl.placement_id, visuals.targetTrackId || resolveDefaultTransferTrackId(comp)); ctxMenu = null; }}>
        Transférer vers « {targetTrackName} »
      </button>
      <div class="tl-ctx-sep"></div>
      <button type="button" class="tl-ctx-item danger" onclick={() => { visuals.selectPlacement(menuPl.placement_id); void visuals.deleteSelectedPlacement(); ctxMenu = null; }}>
        Supprimer ce placement
      </button>
    </div>
  {/if}
{/if}

<style>
  .vt-root { min-height: 0; }
  .vt-scroll { flex: 1 1 auto; overflow: auto; position: relative; }
  .vt-body { position: relative; min-height: 100%; }
  .vt-prep-collapsed { width: 100%; text-align: left; padding: 5px 10px; border: none; border-bottom: 1px solid var(--separator); background: var(--bg-sidebar); color: var(--text-secondary); font-size: 11px; cursor: pointer; }
  .vt-row { display: flex; border-bottom: 1px solid var(--separator); }
  .vt-head { position: sticky; left: 0; z-index: 15; width: var(--tl-head-w, 172px); flex: 0 0 var(--tl-head-w, 172px); display: flex; align-items: center; gap: 4px; padding: 0 6px; background: var(--bg-sidebar); border-right: 1px solid var(--separator); font-size: 11px; cursor: pointer; }
  .vt-head.is-target { background: color-mix(in srgb, var(--accent) 10%, var(--bg-sidebar)); }
  .vt-name { flex: 1 1 auto; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vt-count, .vt-target-tag { font-size: 9.5px; padding: 1px 5px; border-radius: 999px; background: var(--bg-surface); color: var(--text-muted); }
  .vt-target-tag { background: var(--accent-soft); color: var(--accent); font-weight: 700; }
  .vt-lane { position: relative; flex: 1 1 auto; }
  .vt-lane.is-even { background: color-mix(in srgb, var(--text-primary) 2.5%, transparent); }
  .vt-lane.is-hidden { opacity: 0.4; }
  .vt-block { position: absolute; top: 3px; bottom: 3px; border-radius: 5px; display: flex; align-items: center; gap: 4px; overflow: hidden; font-size: 10.5px; cursor: grab; user-select: none; }
  .vt-block:not(.tl-clip) { border: 1px solid var(--border); background: var(--bg-surface); padding: 0 6px; }
  .vt-block.selected { box-shadow: inset 0 0 0 2px var(--accent-fg), 0 0 0 2.5px var(--accent), 0 3px 12px color-mix(in srgb, var(--accent) 42%, transparent); z-index: 10; font-weight: 700; }
  .vt-passage.illustrated { border-color: color-mix(in srgb, var(--success) 55%, transparent); }
  .vt-passage.illustrated .vt-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--success); flex-shrink: 0; }
  .vt-passage.unillustrated { background-image: repeating-linear-gradient(-45deg, transparent, transparent 5px, var(--warning-soft) 5px, var(--warning-soft) 10px); }
  .vt-voice { background: color-mix(in srgb, var(--accent) 16%, var(--bg-surface)); border-color: color-mix(in srgb, var(--accent) 45%, transparent); }
  .vt-wave { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; opacity: 0.55; }
  .vt-wave path { fill: var(--accent); }
  .vt-thumb { width: 22px; height: 22px; object-fit: cover; border-radius: 3px; flex-shrink: 0; }
  .vt-lbl { flex: 1 1 auto; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; pointer-events: none; }
  .vt-badge { font-size: 9px; padding: 1px 4px; border-radius: 3px; font-weight: 700; flex-shrink: 0; }
  .vt-placement.state-proposed .vt-badge { background: var(--warning-soft); color: var(--warning); }
  .vt-placement.state-approved .vt-badge { background: var(--success-soft); color: var(--success); }
  .vt-placement.state-reserved .vt-badge { background: color-mix(in srgb, var(--text-muted) 20%, transparent); color: var(--text-muted); }
  .vt-handle { position: absolute; top: 0; bottom: 0; width: 7px; cursor: ew-resize; }
  .vt-handle.left { left: 0; }
  .vt-handle.right { right: 0; }
  .vt-block.selected .vt-handle::after { content: ''; position: absolute; top: 3px; bottom: 3px; width: 3px; border-radius: 2px; background: var(--accent-fg); box-shadow: 0 0 0 1px var(--accent); }
  .vt-block.selected .vt-handle.left::after { left: 1px; }
  .vt-block.selected .vt-handle.right::after { right: 1px; }
  .vt-delta { position: absolute; top: -16px; left: 4px; font-size: 9.5px; background: var(--bg-panel); color: var(--text-primary); border: 1px solid var(--border); padding: 1px 4px; border-radius: 3px; pointer-events: none; }
  .vt-drop-ghost { position: absolute; top: 3px; bottom: 3px; border: 2px dashed var(--accent); background: var(--accent-soft); border-radius: 5px; pointer-events: none; }
</style>
