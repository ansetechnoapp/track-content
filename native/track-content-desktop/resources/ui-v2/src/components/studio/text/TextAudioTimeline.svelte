<script lang="ts">
  import '../../../styles/timeline-canvas-profiles.css';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';
  import { timelineViewport, TIMELINE_MIN_PX_PER_SEC, TIMELINE_MAX_PX_PER_SEC } from '../../../lib/studio/timelineViewport.svelte';
  import { TEXT_AUDIO_LAYOUT, textAudio } from '../../../lib/textAudio.svelte';
  import { attachNonPassiveWheel } from '../../../lib/timelineWheel';
  import type { ScriptPassage } from '../../../lib/textAudioTypes';
  import { tooltip } from '../../../lib/tooltip';
  import Icon from '../../Icon.svelte';
  import StudioChronologiesStrip from '../timeline/StudioChronologiesStrip.svelte';
  import UnifiedTimelineToolbar from '../timeline/UnifiedTimelineToolbar.svelte';
  import UnifiedTimelineRuler from '../timeline/UnifiedTimelineRuler.svelte';
  import TimelineCanvasSurface from '../timeline/TimelineCanvasSurface.svelte';
  import { studioSelectionSync } from '../../../lib/studio/studioSelectionSync.svelte';
  import type { CanvasHitTarget } from '../timeline/timelineCanvasTypes';
  import { handleCanvasTimelineWheel, observeTimelineHeadWidth, observeTimelineViewportSize } from '../timeline/timelineCanvasWheel';
  import { computeMajorStepSec, trackControlsVisibility } from '../timeline/timelineHelpers';
  import { buildTextAudioCanvasTracks, createTextAudioDrag, formatTextAudioPill, updateTextAudioDrag, type TextAudioDragPreview } from './textAudioTimelineAdapter';

  let rootEl = $state<HTMLElement | null>(null);
  let headWidth = $state(172);
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let laneEl = $state<HTMLDivElement | null>(null);
  let scrollLeft = $state(0);
  let scrollTop = $state(0);
  let viewportW = $state(760);
  let viewportH = $state(180);
  let contextMenu = $state<{ x: number; y: number; passage: ScriptPassage } | null>(null);
  let dropActive = $state(false);
  let dragPreview = $state<TextAudioDragPreview | null>(null);

  const px = $derived(timelineViewport.pxPerSec);
  const rows = $derived(textAudio.rows);
  const passages = $derived(textAudio.passages);
  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const durationUs = $derived(Math.max(studio.durationUs, ...passages.map((p) => p.end_us), 10_000_000));
  const totalSecs = $derived(Math.max(24, Math.ceil(durationUs / 1_000_000) + 8));
  const laneWidthPx = $derived(Math.max(760, Math.ceil(totalSecs * px)));
  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, px)));
  const totalH = $derived(30 + rows.length * 36 + 28);
  const pill = $derived(formatTextAudioPill(textAudio.selectedPassage, studio.selectedClip));
  const canvasTracks = $derived(buildTextAudioCanvasTracks({ comp, rows, passages, selectedPassageId: textAudio.selectedPassageId, selectedClipId: studio.selectedClipId, playheadUs: studio.playheadUs, dragPreview }));

  let restored = false;
  $effect(() => { if (laneEl && !restored) { restored = true; if (timelineViewport.scrollLeft > 0) { laneEl.scrollLeft = timelineViewport.scrollLeft; syncScroll(); } } });
  $effect(() => timelineViewport.registerCanvasTracks(laneEl, () => headWidth, syncScroll, () => canvasTracks));
  $effect(() => observeTimelineHeadWidth(rootEl, (w) => (headWidth = w)));
  $effect(() => observeTimelineViewportSize(laneEl, () => headWidth, (w, h) => { viewportW = w; viewportH = h; }));
  $effect(() => attachNonPassiveWheel(laneEl, (e) => handleCanvasTimelineWheel(e, laneEl, headWidth, syncScroll)));

  function syncScroll(): void {
    if (!laneEl) return;
    scrollLeft = laneEl.scrollLeft; scrollTop = laneEl.scrollTop;
    if (rulerViewportEl) rulerViewportEl.scrollLeft = scrollLeft;
    timelineViewport.setScrollLeft(scrollLeft);
  }

  function onSelect(t: CanvasHitTarget | null): void {
    contextMenu = null;
    if (!t || t.kind === 'empty_track') { if (t) studio.seek(t.timeUs); studio.selectClip(null); textAudio.selectedPassageId = null; return; }
    if (t.trackId === '__passages__' && t.clipId) {
      const p = passages.find((x) => x.passage_id === t.clipId);
      if (!p) return;
      studio.selectClip(null); textAudio.selectPassage(p.passage_id);
      if (studio.toolMode === 'split') { studio.seek(t.timeUs); void textAudio.splitSelectedPassage(); } else textAudio.seek(p.start_us);
      return;
    }
    if (t.clipId) { textAudio.selectedPassageId = null; if (studio.toolMode === 'split') void studio.splitClipAtTime(t.clipId, t.timeUs); else studio.selectClip(t.clipId, false); }
  }

  function onDragStart(t: CanvasHitTarget, ev: PointerEvent): void {
    if (studio.toolMode === 'split') return;
    const next = createTextAudioDrag(t, ev.clientX, studio.allClips);
    if (!next) return;
    studio.setTimelineDragActive(true);
    if (app.activeProject.projectId) workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
    dragPreview = next;
  }

  const onDragCancel = () => { dragPreview = null; studio.setTimelineDragActive(false); };
  function onDragEnd(): void {
    const d = dragPreview; onDragCancel();
    if (d && (d.nextStartUs !== d.originalStartUs || d.nextDurationUs !== d.originalDurationUs)) {
      void studio.moveOrTrimClip(d.clipId, { startUs: Math.round(d.nextStartUs), durationUs: Math.round(d.nextDurationUs) });
    }
  }
</script>

{#snippet selectionIsland()}
  <span class="tl-context-pill" use:tooltip={{ label: pill }}>{pill}</span>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
<section class="studio-timeline is-fill tt-root" bind:this={rootEl} style="--tl-head-w:{headWidth}px;" aria-label="Timeline Texte & Audio" onclick={() => (contextMenu = null)} ondragover={(e) => { if (e.dataTransfer?.types.includes('application/x-tc-text-preset')) { e.preventDefault(); dropActive = true; } }} ondragleave={() => (dropActive = false)}>
  <StudioChronologiesStrip summary={comp ? `${comp.name} · ${passages.length} passage(s)` : undefined} />
  <UnifiedTimelineToolbar
    {comp} {fps} {durationUs}
    canSplit={Boolean(textAudio.selectedPassage || studio.selectedClipId || comp)}
    splitLabel={textAudio.selectedPassage ? 'Scinder le passage' : 'Couper au curseur'}
    canDelete={Boolean(textAudio.selectedPassage || studio.selectedClipId)}
    canRippleDelete={Boolean(studio.selectedClipId)}
    onSplit={() => (textAudio.selectedPassage ? void textAudio.splitSelectedPassage() : void studio.splitAtPlayhead())}
    onDelete={() => (textAudio.selectedPassage ? void textAudio.deleteSelectedPassage() : void studio.deleteSelectedClip(false))}
    onRippleDelete={() => void studio.deleteSelectedClip(true)}
    micActive={false} onMic={() => { app.openStudioView('audio_workshop'); app.notify('info', 'Atelier Audio ouvert.'); }}
    showPreviewAxis={false} zoomValue={px} zoomMin={TIMELINE_MIN_PX_PER_SEC} zoomMax={TIMELINE_MAX_PX_PER_SEC}
    zoomLabel={`${Math.round((px / 48) * 100)} %`}
    onZoomOut={() => timelineViewport.setPxPerSec(px / 1.4)} onZoomIn={() => timelineViewport.setPxPerSec(px * 1.4)}
    onZoomChange={(n) => timelineViewport.setPxPerSec(n)}
    onFit={() => { timelineViewport.fitDuration(durationUs, Math.max(240, viewportW)); if (laneEl) { laneEl.scrollLeft = 0; syncScroll(); } }}
    contextualIsland={textAudio.selectedPassage || studio.selectedClip ? selectionIsland : undefined}
  />

  <UnifiedTimelineRuler cornerLabel={`Pistes (${rows.length + 1})`} {laneWidthPx} pxPerSec={px} {fps} {totalSecs} playheadUs={studio.playheadUs} markers={comp?.timeline_markers ?? []} bind:rulerViewportEl onSeek={(us) => studio.seek(us)} onDeleteMarker={(id) => void studio.deleteMarker(id)} />

  <div class="tl-tracks-scroll tt-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={laneEl} onscroll={syncScroll}>
    <div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {laneWidthPx}px); min-height:{totalH}px;">
      <div class="tl-headers">
        <div class="tl-track-head tt-passages-head"><span class="tl-track-name">Passages ({passages.length})</span></div>
        {#each rows as row (row.id)}
          {@const tr = comp?.tracks.find((t) => t.track_id === row.trackId)}
          {@const ctrl = tr && comp ? trackControlsVisibility(comp, tr) : null}
          <div class="tl-track-head tt-row-head" class:locked={Boolean(tr?.locked)}>
            <span class="tl-track-name" use:tooltip={{ label: row.label }}>{row.label}</span>
            {#if tr && ctrl}
              <div class="tl-track-actions">
                <button type="button" class="icon-btn" class:active={tr.locked} onclick={() => void studio.toggleTrackField(tr.track_id, 'locked')}><Icon name={tr.locked ? 'lock' : 'unlock'} size={11} /></button>
                {#if ctrl.showEye}<button type="button" class="icon-btn" class:active={!tr.visible} onclick={() => void studio.toggleTrackField(tr.track_id, 'visible')}><Icon name={tr.visible ? 'eye' : 'eyeOff'} size={11} /></button>{/if}
                {#if ctrl.showSpeaker}<button type="button" class="icon-btn" class:active={tr.muted} onclick={() => void studio.toggleTrackField(tr.track_id, 'muted')}><Icon name={tr.muted ? 'volumeOff' : 'volume'} size={11} /></button>{/if}
              </div>
            {/if}
          </div>
        {/each}
        <div class="tl-track-head tt-new-track-head" class:active={dropActive}><span class="tl-track-name muted">+ Nouvelle piste texte</span></div>
      </div>

      <div class="tl-lanes-wrap" style="width:{laneWidthPx}px; min-height:{totalH}px;">
        <div class="tl-canvas-host" style="left:var(--tl-head-w, 172px); width:{viewportW}px; height:{Math.min(viewportH, Math.max(totalH, viewportH))}px;">
          <TimelineCanvasSurface
            tracks={canvasTracks} pixelsPerSecond={px} scrollLeftPx={scrollLeft} scrollTopPx={scrollTop}
            playheadUs={studio.playheadUs} gridStepSeconds={majorStepSec} splitMode={studio.toolMode === 'split'}
            {onSelect} {onDragStart} {onDragEnd} {onDragCancel} revealHalo={studioSelectionSync.revealHalo}
            onDragMove={(_t, ev) => { if (dragPreview) dragPreview = updateTextAudioDrag(dragPreview, ev.clientX, px, studio.autoSnap ? TEXT_AUDIO_LAYOUT.snappingPx : 0); }}
            onContextMenu={(t, ev) => { const p = t?.trackId === '__passages__' && t.clipId ? passages.find((x) => x.passage_id === t.clipId) : null; if (p) { studio.selectClip(null); textAudio.selectPassage(p.passage_id); contextMenu = { x: ev.clientX, y: ev.clientY, passage: p }; } }}
            onDropMedia={(t, ev) => { const preset = ev.dataTransfer?.getData('application/x-tc-text-preset'); dropActive = false; if (preset) void studio.addTextPreset(preset, t?.timeUs ?? studio.playheadUs, undefined, true).then(() => textAudio.refresh()); }}
          />
        </div>
      </div>
    </div>
  </div>

  {#if contextMenu}
    {@const p = contextMenu.passage}
    <div class="tt-menu" style="left:{contextMenu.x}px; top:{contextMenu.y}px;" role="menu">
      <div class="tt-menu-title">{p.text.slice(0, 40) || 'Passage'}</div>
      <div class="tt-menu-sep"></div>
      <button type="button" class="tt-menu-item" disabled={!(studio.playheadUs > p.start_us && studio.playheadUs < p.end_us)} onclick={() => { contextMenu = null; void textAudio.splitSelectedPassage(); }}>✂ Scinder (S)</button>
      <button type="button" class="tt-menu-item" onclick={() => { contextMenu = null; void textAudio.deleteSelectedPassage(); }}>Supprimer</button>
      <div class="tt-menu-sep"></div>
      <button type="button" class="tt-menu-item" onclick={() => { contextMenu = null; void textAudio.markPassage(p.passage_id, 'reviewed'); }}>✓ Revu</button>
      <button type="button" class="tt-menu-item" onclick={() => { contextMenu = null; void textAudio.markPassage(p.passage_id, 'in_progress'); }}>En travail</button>
      <button type="button" class="tt-menu-item" onclick={() => { contextMenu = null; void textAudio.markPassage(p.passage_id, 'needs_review'); }}>À revoir</button>
    </div>
  {/if}
</section>
