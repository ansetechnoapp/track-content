<script lang="ts">
  import '../../../styles/timeline-canvas-profiles.css';
  import { studio, formatTimecode } from '../../../lib/studio.svelte';
  import { timelineViewport, TIMELINE_MIN_PX_PER_SEC, TIMELINE_MAX_PX_PER_SEC } from '../../../lib/studio/timelineViewport.svelte';
  import { audio, audioKindKey, kindLabel } from '../../../lib/audio.svelte';
  import { attachNonPassiveWheel } from '../../../lib/timelineWheel';
  import { tooltip } from '../../../lib/tooltip';
  import Icon from '../../Icon.svelte';
  import StudioChronologiesStrip from '../timeline/StudioChronologiesStrip.svelte';
  import UnifiedTimelineToolbar from '../timeline/UnifiedTimelineToolbar.svelte';
  import UnifiedTimelineRuler from '../timeline/UnifiedTimelineRuler.svelte';
  import TimelineCanvasSurface from '../timeline/TimelineCanvasSurface.svelte';
  import { studioSelectionSync } from '../../../lib/studio/studioSelectionSync.svelte';
  import type { CanvasHitTarget } from '../timeline/timelineCanvasTypes';
  import { handleCanvasTimelineWheel, observeTimelineHeadWidth, observeTimelineViewportSize } from '../timeline/timelineCanvasWheel';
  import { computeMajorStepSec } from '../timeline/timelineHelpers';
  import {
    AUDIO_CUES_HEIGHT, AUDIO_REF_HEIGHT, buildAudioCanvasTracks, buildAudioDragCommitPatch,
    computeAudioMeterLevel, computeSnappedAudioDeltaUs, decodeAudioWaveformPeaks, startAudioDragFromHit,
    type AudioDragState, type AudioEnvelopeDragState,
  } from './audioTimelineAdapter';

  let rootEl = $state<HTMLElement | null>(null);
  let rawHeadWidth = $state(172);
  const headWidth = $derived(timelineViewport.compactTrackHeaders ? 104 : rawHeadWidth);
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let scrollEl = $state<HTMLElement | null>(null);
  let scrollLeft = $state(0);
  let scrollTop = $state(0);
  let lanesViewportWidth = $state(640);
  let viewportHeight = $state(240);
  let menu = $state<{ clipId: string; x: number; y: number } | null>(null);
  let waveformPeaks = $state<Record<string, number[]>>({});
  const inflightWaveforms = new Set<string>();
  let drag = $state<AudioDragState | null>(null);
  let envelopeDrag = $state<AudioEnvelopeDragState | null>(null);

  const fps = $derived(studio.activeComp && studio.activeComp.fps_den > 0 ? studio.activeComp.fps_num / studio.activeComp.fps_den : 30);
  const px = $derived(timelineViewport.pxPerSec);
  const totalSecs = $derived(Math.max(24, Math.ceil(audio.durationUs / 1_000_000) + 8));
  const contentWidth = $derived(Math.max(lanesViewportWidth, Math.ceil(totalSecs * px)));
  const rowHeight = $derived(Math.max(42, audio.rowHeight));
  const clips = $derived(audio.clips);
  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, px)));
  const totalH = $derived(AUDIO_REF_HEIGHT + AUDIO_CUES_HEIGHT + rowHeight * 3);
  const menuClip = $derived(menu ? audio.clipById(menu.clipId) : null);
  const canvasTracks = $derived(buildAudioCanvasTracks({ comp: audio.composition, clips, passages: audio.passages, rowHeight, selectedClipId: studio.selectedClipId, waveformPeaks, rowFlags: audio.rowFlags, treatmentFor: (id) => audio.treatmentFor(id), drag, envelopeDrag }));

  let restored = false;
  $effect(() => { if (scrollEl && !restored) { restored = true; if (timelineViewport.scrollLeft > 0) { scrollEl.scrollLeft = timelineViewport.scrollLeft; syncScroll(); } } });
  $effect(() => timelineViewport.registerCanvasTracks(scrollEl, () => headWidth, syncScroll, () => canvasTracks));
  $effect(() => observeTimelineHeadWidth(rootEl, (w) => (rawHeadWidth = w)));
  $effect(() => observeTimelineViewportSize(scrollEl, () => headWidth, (w, h) => { lanesViewportWidth = w; viewportHeight = h; }));
  $effect(() => attachNonPassiveWheel(scrollEl, (e) => handleCanvasTimelineWheel(e, scrollEl, headWidth, syncScroll)));
  $effect(() => {
    for (const clip of clips) {
      const asset = audio.assets.find((i) => i.asset_id === clip.asset_id);
      const p = asset?.path;
      if (!p || waveformPeaks[p] || inflightWaveforms.has(p)) continue;
      inflightWaveforms.add(p);
      void decodeAudioWaveformPeaks(p, asset?.duration_us ?? clip.duration_us).then((peaks) => { inflightWaveforms.delete(p); if (peaks) waveformPeaks = { ...waveformPeaks, [p]: peaks }; });
    }
  });

  function syncScroll(): void {
    if (!scrollEl) return;
    scrollLeft = scrollEl.scrollLeft; scrollTop = scrollEl.scrollTop;
    if (rulerViewportEl) rulerViewportEl.scrollLeft = scrollLeft;
    timelineViewport.setScrollLeft(scrollLeft);
  }
  function setRowFlag(kind: 'voice' | 'music' | 'effects', flag: 'muted' | 'solo' | 'locked'): void {
    void audio.setTrackFlags(kind, { [flag]: !audio.rowFlags?.[kind]?.[flag] });
  }
  function onSelect(t: CanvasHitTarget | null): void {
    menu = null;
    if (!t || t.kind === 'empty_track') { if (t) audio.seek(t.timeUs); audio.selectClip(null); return; }
    if (t.trackId === '__ref__' || t.trackId === '__cues__') {
      const hit = canvasTracks.find((x) => x.id === t.trackId)?.clips.find((c) => c.id === t.clipId);
      audio.seek(hit ? hit.startUs : t.timeUs);
      return;
    }
    if (t.clipId) { audio.selectClip(t.clipId); if (studio.toolMode === 'split') void studio.splitClipAtTime(t.clipId, t.timeUs); }
  }
  function onDragStart(t: CanvasHitTarget, ev: PointerEvent): void {
    if (studio.toolMode === 'split' || !t.clipId || t.trackId === '__ref__' || t.trackId === '__cues__') return;
    const clip = audio.clipById(t.clipId);
    if (!clip) return;
    studio.setTimelineDragActive(true);
    const res = startAudioDragFromHit(t, ev, clip, audio.treatmentFor(clip.clip_id));
    drag = res.drag; envelopeDrag = res.envelopeDrag;
  }
  function onDragMove(_t: CanvasHitTarget, ev: PointerEvent): void {
    if (envelopeDrag) {
      const { index, startGain, startY, points } = envelopeDrag;
      const rowPx = Math.max(12, rowHeight - 16);
      envelopeDrag = { ...envelopeDrag, points: points.map((p, i) => (i === index ? { ...p, gain: Math.min(1, Math.max(0, startGain - (ev.clientY - startY) / rowPx)) } : p)) };
      return;
    }
    if (!drag || (drag.deltaUs === 0 && Math.abs(ev.clientX - drag.startX) <= 3)) return;
    drag = { ...drag, deltaUs: computeSnappedAudioDeltaUs(drag, ev.clientX, px, studio.autoSnap, studio.playheadUs, clips) };
  }
  function onDragCancel(): void {
    drag = null; envelopeDrag = null;
    studio.setTimelineDragActive(false);
  }
  function onDragEnd(): void {
    studio.setTimelineDragActive(false);
    if (envelopeDrag) { const e = envelopeDrag; envelopeDrag = null; void audio.updateClip(e.clipId, { envelope: e.points }); return; }
    const d = drag; drag = null;
    if (!d || d.deltaUs === 0) return;
    const clip = audio.clipById(d.clipId);
    if (clip) void audio.updateClip(clip.clip_id, buildAudioDragCommitPatch(clip, d));
  }
</script>

<section class="studio-timeline is-fill tl-shell" class:compact-headers={timelineViewport.compactTrackHeaders} bind:this={rootEl} style="--tl-head-w:{headWidth}px;">
  <StudioChronologiesStrip summary={studio.activeComp ? `${studio.activeComp.name} · ${clips.length} clip(s) audio` : undefined} />
  <UnifiedTimelineToolbar
    comp={studio.activeComp} {fps} durationUs={audio.durationUs}
    onSplit={() => void studio.splitAtPlayhead()} onDelete={() => void studio.deleteSelectedClip(false)} onRippleDelete={() => void studio.deleteSelectedClip(true)}
    micAvailable={false} micDetail="Capture micro non raccordée" showPreviewAxis={false}
    zoomValue={px} zoomMin={TIMELINE_MIN_PX_PER_SEC} zoomMax={TIMELINE_MAX_PX_PER_SEC} zoomLabel={`${Math.round((px / 48) * 100)} %`}
    onZoomOut={() => timelineViewport.setPxPerSec(px / 1.35)} onZoomIn={() => timelineViewport.setPxPerSec(px * 1.35)}
    onZoomChange={(n) => timelineViewport.setPxPerSec(n)}
    onFit={() => { timelineViewport.fitDuration(audio.durationUs, lanesViewportWidth); if (scrollEl) { scrollEl.scrollLeft = 0; syncScroll(); } }}
  >
    {#snippet contextualIsland()}
      <button type="button" class="tl-tool-btn icon-only" class:active={audio.ducking.music} use:tooltip={{ label: 'Ducking Musique' }} onclick={() => void audio.duckTrack('music', !audio.ducking.music)}><Icon name="ducking" size={13} /></button>
      <button type="button" class="tl-tool-btn icon-only" class:active={audio.monitor.mono} use:tooltip={{ label: 'Écoute mono' }} onclick={() => void audio.setMonitor({ mono: !audio.monitor.mono })}><Icon name="monoAudio" size={13} /></button>
      <button type="button" class="tl-tool-btn icon-only" use:tooltip={{ label: 'Densité', detail: `${rowHeight} px` }} onclick={() => audio.cycleRowHeight()}><Icon name="rowDensity" size={13} /></button>
      <span class="tl-meter-pill" class:live={Boolean(audio.meter?.available)}><span class="tl-meter-dot"></span></span>
    {/snippet}
  </UnifiedTimelineToolbar>

  <UnifiedTimelineRuler cornerLabel="Pistes (5)" laneWidthPx={contentWidth} pxPerSec={px} {fps} {totalSecs} playheadUs={studio.playheadUs} markers={studio.activeComp?.timeline_markers ?? []} bind:rulerViewportEl dragActive={Boolean(drag)} onSeek={(us) => audio.seek(us)} onDeleteMarker={(id) => void studio.deleteMarker(id)} />

  <div class="tl-tracks-scroll audio-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={scrollEl} onscroll={syncScroll}>
    <div class="tl-tracks-canvas" style={`width:calc(var(--tl-head-w, 172px) + ${contentWidth}px); min-height:${totalH}px;`}>
      <div class="tl-headers audio-headers">
        <div class="tl-header ref" style={`height:${AUDIO_REF_HEIGHT}px`}>V1 · Frames</div>
        <div class="tl-header cues" style={`height:${AUDIO_CUES_HEIGHT}px`}>Passages (repère)</div>
        {#each (['voice', 'music', 'effects'] as const) as bus (bus)}
          <div class="tl-header track" style={`height:${rowHeight}px`}>
            <div class="track-top">
              <span class="track-label {bus}">{bus === 'voice' ? 'Voix' : bus === 'music' ? 'Musique' : 'Effets sonores'}</span>
              <span class="track-actions">
                {#if bus === 'voice'}<button type="button" class="mini" onclick={() => audio.setLeftTab('voice')}>+ Voix</button>{/if}
                <button type="button" class="mini" class:on={audio.rowFlags?.[bus]?.muted} onclick={() => setRowFlag(bus, 'muted')}>M</button>
                <button type="button" class="mini" class:on={audio.rowFlags?.[bus]?.solo} onclick={() => setRowFlag(bus, 'solo')}>S</button>
                <button type="button" class="mini" class:on={audio.rowFlags?.[bus]?.locked} onclick={() => setRowFlag(bus, 'locked')}>L</button>
              </span>
            </div>
            {#if bus !== 'voice'}
              <button type="button" class="duck-mini" class:on={audio.ducking[bus]} onclick={() => void audio.duckTrack(bus, !audio.ducking[bus])}>{audio.ducking[bus] ? 'Ducking · ON' : 'S’efface sous Voix'}</button>
            {/if}
            <span class="mini-vu"><span style={`height:${computeAudioMeterLevel(audio.meter, bus) * 100}%`}></span></span>
          </div>
        {/each}
      </div>

      <div class="tl-lanes-wrap" style={`width:${contentWidth}px; min-height:${totalH}px;`}>
        <div class="tl-canvas-host" style={`left:var(--tl-head-w, 172px); width:${lanesViewportWidth}px; height:${Math.min(viewportHeight, Math.max(totalH, viewportHeight))}px;`}>
          <TimelineCanvasSurface
            tracks={canvasTracks} pixelsPerSecond={px} scrollLeftPx={scrollLeft} scrollTopPx={scrollTop}
            playheadUs={studio.playheadUs} gridStepSeconds={majorStepSec} splitMode={studio.toolMode === 'split'}
            {onSelect} {onDragStart} {onDragMove} {onDragEnd} {onDragCancel} revealHalo={studioSelectionSync.revealHalo}
            onDoubleClick={(t) => { const c = t?.clipId && t.trackId !== '__ref__' && t.trackId !== '__cues__' ? audio.clipById(t.clipId) : null; if (c && t) void audio.updateClip(c.clip_id, { addEnvelopeAtUs: Math.max(0, t.timeUs - c.start_us) }); }}
            onContextMenu={(t, ev) => { if (t?.clipId && t.trackId !== '__ref__' && t.trackId !== '__cues__') { audio.selectClip(t.clipId); menu = { clipId: t.clipId, x: ev.clientX, y: ev.clientY }; } }}
            onDropMedia={(t, ev) => { if (ev.dataTransfer?.files?.length) void studio.importDroppedFiles(ev.dataTransfer.files, { startUs: t?.timeUs ?? studio.playheadUs, insertOnTimeline: true }); }}
          />
        </div>
      </div>
    </div>
  </div>
</section>

{#if menu && menuClip}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="tl-menu-scrim" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div class="tl-menu" style={`left:${menu.x}px;top:${menu.y}px;`}>
    <button type="button" class="menu-item" onclick={() => { audio.seek(menuClip.start_us); menu = null; }}>Sauter au curseur</button>
    {#if menuClip.voiceover_generation?.status === 'candidate'}
      <button type="button" class="menu-item" onclick={() => { void audio.candidateAction(menuClip.clip_id, 'validate'); menu = null; }}>Valider la prise</button>
      <button type="button" class="menu-item danger" onclick={() => { void audio.candidateAction(menuClip.clip_id, 'reject'); menu = null; }}>Rejeter la prise</button>
    {/if}
    <div class="menu-sep">Type</div>
    {#each ([['voice', 'Voix'], ['music', 'Musique'], ['effect', 'SFX']] as const) as [id, label] (id)}
      <button type="button" class="menu-item" onclick={() => { void audio.updateClip(menuClip.clip_id, { kind: id }); menu = null; }}>→ {label}</button>
    {/each}
    <div class="menu-sep"></div>
    <button type="button" class="menu-item danger" onclick={() => { studio.selectClip(menuClip.clip_id); void studio.deleteSelectedClip(false); menu = null; }}>Supprimer</button>
    <div class="menu-sep">{kindLabel(audioKindKey(menuClip.kind))} · {formatTimecode(menuClip.start_us)}</div>
  </div>
{/if}
