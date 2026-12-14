<script lang="ts">
  import { flushSync } from 'svelte';
  import { studio, formatTimecode } from '../../../lib/studio.svelte';
  import {
    timelineViewport,
    TIMELINE_MIN_PX_PER_SEC,
    TIMELINE_MAX_PX_PER_SEC,
  } from '../../../lib/studio/timelineViewport.svelte';
  import { bridge } from '../../../lib/ipc';
  import {
    audio,
    audioKindKey,
    formatSeconds,
    kindLabel,
  } from '../../../lib/audio.svelte';
  import {
    attachNonPassiveWheel,
    computeWheelZoomFactor,
    isZoomWheelGesture,
    normalizeWheelDelta,
  } from '../../../lib/timelineWheel';
  import type { AudioClipFull } from '../../../lib/audioTypes';
  import { tooltip } from '../../../lib/tooltip';
  import Icon from '../../Icon.svelte';
  import StudioChronologiesStrip from '../timeline/StudioChronologiesStrip.svelte';
  import UnifiedTimelineToolbar from '../timeline/UnifiedTimelineToolbar.svelte';
  import UnifiedTimelineRuler from '../timeline/UnifiedTimelineRuler.svelte';
  import {
    buildRulerTicks,
    computeMajorStepSec,
    computeTimelineHeadWidth,
  } from '../timeline/timelineHelpers';
  import { buildWaveformPath } from '../timeline/timelineMediaVisuals';

  const REF_HEIGHT = 28;
  const CUES_HEIGHT = 32;
  const WAVEFORM_BINS = 220;

  let rootEl = $state<HTMLElement | null>(null);
  let headWidth = $state(172);
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let scrollEl = $state<HTMLElement | null>(null);
  let contentEl = $state<HTMLElement | null>(null);
  let viewportWidth = $state(800);
  let menu = $state<{ clipId: string; x: number; y: number } | null>(null);
  let waveformPeaks = $state<Record<string, number[]>>({});
  const inflightWaveforms = new Set<string>();

  type DragMode = 'move' | 'trim-left' | 'trim-right' | 'fade-in' | 'fade-out';
  interface DragState {
    clipId: string;
    mode: DragMode;
    startX: number;
    startStart: number;
    startDuration: number;
    startSourceIn: number;
    startFadeIn: number;
    startFadeOut: number;
    deltaUs: number;
  }
  let drag = $state<DragState | null>(null);
  let envelopeDrag = $state<{
    clipId: string;
    index: number;
    points: Array<{ time_us: number; gain: number }>;
  } | null>(null);

  const fps = $derived(
    studio.activeComp && studio.activeComp.fps_den > 0
      ? studio.activeComp.fps_num / studio.activeComp.fps_den
      : 30,
  );
  const px = $derived(timelineViewport.pxPerSec);
  let audioScrollRestored = false;
  $effect(() => {
    if (scrollEl && !audioScrollRestored) {
      audioScrollRestored = true;
      if (timelineViewport.scrollLeft > 0) {
        scrollEl.scrollLeft = timelineViewport.scrollLeft;
        syncRulerScroll();
      }
    }
  });
  const durationSec = $derived(audio.durationUs / 1_000_000);
  const totalSecs = $derived(Math.max(24, Math.ceil(durationSec) + 8));
  const lanesViewportWidth = $derived(Math.max(240, viewportWidth - headWidth));
  const contentWidth = $derived(Math.max(lanesViewportWidth, Math.ceil(totalSecs * px)));
  const rowHeight = $derived(Math.max(42, audio.rowHeight));
  const clips = $derived(audio.clips);

  $effect(() => {
    if (!scrollEl) return;
    const observer = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width;
      if (width && width > 0) viewportWidth = width;
    });
    observer.observe(scrollEl);
    return () => observer.disconnect();
  });

  // Decode real audio peaks via Web Audio API when no precomputed waveform image exists
  async function loadWaveformForPath(localPath: string): Promise<void> {
    if (!localPath || waveformPeaks[localPath] || inflightWaveforms.has(localPath)) return;
    inflightWaveforms.add(localPath);
    try {
      const url = bridge.mediaUrl(localPath);
      const response = await fetch(url);
      if (!response.ok) return;
      const arrayBuf = await response.arrayBuffer();
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return;
      const ctx = new AudioCtx();
      try {
        const decoded = await ctx.decodeAudioData(arrayBuf.slice(0));
        const channel = decoded.getChannelData(0);
        const blockSize = Math.max(1, Math.floor(channel.length / WAVEFORM_BINS));
        const bins: number[] = [];
        let maxPeak = 0.001;
        for (let i = 0; i < WAVEFORM_BINS; i++) {
          const start = i * blockSize;
          const end = Math.min(channel.length, start + blockSize);
          let peak = 0;
          const step = Math.max(1, Math.floor((end - start) / 128));
          for (let j = start; j < end; j += step) {
            const abs = Math.abs(channel[j]);
            if (abs > peak) peak = abs;
          }
          bins.push(peak);
          if (peak > maxPeak) maxPeak = peak;
        }
        const normalized = bins.map((v) => Math.max(0.06, Math.min(1, v / maxPeak)));
        waveformPeaks = { ...waveformPeaks, [localPath]: normalized };
      } finally {
        void ctx.close().catch(() => undefined);
      }
    } catch {
      // Ignore decode failures on unsupported codecs
    } finally {
      inflightWaveforms.delete(localPath);
    }
  }

  $effect(() => {
    for (const clip of clips) {
      if (audio.waveformUrl(clip)) continue;
      const asset = audio.assets.find((item) => item.asset_id === clip.asset_id);
      if (asset?.path && !waveformPeaks[asset.path]) {
        void loadWaveformForPath(asset.path);
      }
    }
  });

  function peaksFor(clip: AudioClipFull): number[] | null {
    const asset = audio.assets.find((item) => item.asset_id === clip.asset_id);
    if (!asset?.path) return null;
    return waveformPeaks[asset.path] ?? null;
  }

  function assetName(clip: AudioClipFull): string {
    return audio.assets.find((item) => item.asset_id === clip.asset_id)?.name ?? clip.clip_id;
  }

  function draftOf(clip: AudioClipFull): {
    startUs: number;
    durationUs: number;
    sourceInUs: number;
    fadeInUs: number;
    fadeOutUs: number;
  } {
    if (drag && drag.clipId === clip.clip_id) {
      const delta = drag.deltaUs;
      if (drag.mode === 'move') {
        return {
          startUs: Math.max(0, drag.startStart + delta),
          durationUs: drag.startDuration,
          sourceInUs: drag.startSourceIn,
          fadeInUs: clip.fade_in_us,
          fadeOutUs: clip.fade_out_us,
        };
      }
      if (drag.mode === 'trim-left') {
        const maxDelta = drag.startDuration - 100_000;
        const applied = Math.min(Math.max(delta, -drag.startStart), maxDelta);
        return {
          startUs: Math.max(0, drag.startStart + applied),
          durationUs: drag.startDuration - applied,
          sourceInUs: Math.max(0, drag.startSourceIn + applied),
          fadeInUs: clip.fade_in_us,
          fadeOutUs: clip.fade_out_us,
        };
      }
      if (drag.mode === 'trim-right') {
        return {
          startUs: drag.startStart,
          durationUs: Math.max(100_000, drag.startDuration + delta),
          sourceInUs: drag.startSourceIn,
          fadeInUs: clip.fade_in_us,
          fadeOutUs: clip.fade_out_us,
        };
      }
      if (drag.mode === 'fade-in') {
        return {
          startUs: clip.start_us,
          durationUs: clip.duration_us,
          sourceInUs: clip.source_in_us,
          fadeInUs: Math.min(
            clip.duration_us - clip.fade_out_us,
            Math.max(0, drag.startFadeIn + delta),
          ),
          fadeOutUs: clip.fade_out_us,
        };
      }
      return {
        startUs: clip.start_us,
        durationUs: clip.duration_us,
        sourceInUs: clip.source_in_us,
        fadeInUs: clip.fade_in_us,
        fadeOutUs: Math.min(
          clip.duration_us - clip.fade_in_us,
          Math.max(0, drag.startFadeOut + delta),
        ),
      };
    }
    return {
      startUs: clip.start_us,
      durationUs: clip.duration_us,
      sourceInUs: clip.source_in_us,
      fadeInUs: clip.fade_in_us,
      fadeOutUs: clip.fade_out_us,
    };
  }

  function clipStyle(clip: AudioClipFull): string {
    const draft = draftOf(clip);
    const left = (draft.startUs / 1_000_000) * px;
    const width = Math.max(6, (draft.durationUs / 1_000_000) * px);
    return `left:${left}px;width:${width}px;`;
  }

  function startDrag(clip: AudioClipFull, mode: DragMode, event: PointerEvent): void {
    event.preventDefault();
    event.stopPropagation();
    audio.selectClip(clip.clip_id);
    drag = {
      clipId: clip.clip_id,
      mode,
      startX: event.clientX,
      startStart: clip.start_us,
      startDuration: clip.duration_us,
      startSourceIn: clip.source_in_us,
      startFadeIn: clip.fade_in_us,
      startFadeOut: clip.fade_out_us,
      deltaUs: 0,
    };
    let dragMoved = false;
    studio.setTimelineDragActive(true);
    const onMove = (ev: PointerEvent) => {
      if (!drag) return;
      if (!dragMoved && Math.abs(ev.clientX - drag.startX) <= 3) return;
      dragMoved = true;
      let deltaUs = ((ev.clientX - drag.startX) / px) * 1_000_000;
      if (studio.autoSnap) {
        const snapUs = (AUDIO_SNAP_PX / px) * 1_000_000;
        const target = drag.startStart + deltaUs;
        const edges = [
          0,
          Math.round(studio.playheadUs),
          ...clips.map((item) => item.start_us),
          ...clips.map((item) => item.start_us + item.duration_us),
        ];
        for (const edge of edges) {
          if (Math.abs(target - edge) < snapUs) {
            deltaUs = edge - drag.startStart;
            break;
          }
        }
      }
      drag.deltaUs = Math.round(deltaUs);
    };
    const cleanupDrag = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      studio.setTimelineDragActive(false);
    };
    const onCancel = () => {
      cleanupDrag();
      drag = null;
    };
    const onPointerUp = () => {
      cleanupDrag();
      const current = drag;
      if (!current || current.deltaUs === 0) {
        drag = null;
        return;
      }
      const draft = draftOf(clip);
      drag = null;
      const patch: Record<string, number> = {};
      if (mode === 'move' || mode === 'trim-left') patch.startUs = draft.startUs;
      if (mode === 'move' || mode === 'trim-left' || mode === 'trim-right')
        patch.durationUs = draft.durationUs;
      if (mode === 'trim-left') patch.sourceInUs = draft.sourceInUs;
      if (mode === 'fade-in') patch.fadeInUs = draft.fadeInUs;
      if (mode === 'fade-out') patch.fadeOutUs = draft.fadeOutUs;
      void audio.updateClip(clip.clip_id, patch);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('blur', onCancel);
  }

  const AUDIO_SNAP_PX = 6;

  function seekFromEvent(event: MouseEvent): void {
    if (!contentEl) return;
    const rect = contentEl.getBoundingClientRect();
    const x = Math.max(0, event.clientX - rect.left);
    audio.seek((x / px) * 1_000_000);
  }

  function startEnvelopeDrag(
    clip: AudioClipFull,
    index: number,
    event: PointerEvent,
  ): void {
    event.preventDefault();
    event.stopPropagation();
    const treatment = audio.treatmentFor(clip.clip_id);
    const points = (treatment.envelope ?? []).map((point) => ({ ...point }));
    if (!points[index]) return;
    envelopeDrag = { clipId: clip.clip_id, index, points };
    const startY = event.clientY;
    const startGain = points[index].gain;
    const rowPx = Math.max(12, rowHeight - 24);
    studio.setTimelineDragActive(true);
    const onMove = (ev: PointerEvent) => {
      if (!envelopeDrag) return;
      const pointsNext = envelopeDrag.points.map((point, position) =>
        position === envelopeDrag!.index
          ? {
              ...point,
              gain: Math.min(1, Math.max(0, startGain - (ev.clientY - startY) / rowPx)),
            }
          : point,
      );
      envelopeDrag = { ...envelopeDrag, points: pointsNext };
    };
    const cleanupEnvDrag = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      studio.setTimelineDragActive(false);
    };
    const onCancel = () => {
      cleanupEnvDrag();
      envelopeDrag = null;
    };
    const onPointerUp = () => {
      cleanupEnvDrag();
      const current = envelopeDrag;
      envelopeDrag = null;
      if (!current) return;
      void audio.updateClip(clip.clip_id, { envelope: current.points });
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('blur', onCancel);
  }

  function pointsOf(clip: AudioClipFull) {
    if (envelopeDrag && envelopeDrag.clipId === clip.clip_id) return envelopeDrag.points;
    return audio.treatmentFor(clip.clip_id).envelope ?? [];
  }

  function meterLevel(bus: 'voice' | 'music' | 'effects'): number {
    const entry = audio.meter?.[bus];
    if (!entry || !audio.meter?.available) return 0;
    const peak = Math.max(entry.peakLeft, entry.peakRight);
    return Math.min(1, Math.max(0, (20 * Math.log10(Math.max(peak, 0.0001)) + 60) / 66));
  }

  function fitZoom(): void {
    timelineViewport.fitDuration(audio.durationUs, lanesViewportWidth);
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

  function onWheel(event: WheelEvent): void {
    if (!scrollEl) return;
    if (isZoomWheelGesture(event)) {
      event.preventDefault();
      const factor = computeWheelZoomFactor(event);
      if (factor === 1) return;
      const rect = scrollEl.getBoundingClientRect();
      const lanesVp = Math.max(1, scrollEl.clientWidth - headWidth);
      const offsetX = Math.max(0, Math.min(lanesVp, event.clientX - (rect.left + headWidth)));
      const anchorSec = (scrollEl.scrollLeft + offsetX) / Math.max(1, px);
      flushSync(() => {
        timelineViewport.setPxPerSec(px * factor);
      });
      scrollEl.scrollLeft = Math.max(0, anchorSec * px - offsetX);
      syncRulerScroll();
    } else if (
      event.altKey ||
      (scrollEl.scrollHeight <= scrollEl.clientHeight && Math.abs(event.deltaY) > Math.abs(event.deltaX))
    ) {
      event.preventDefault();
      scrollEl.scrollLeft = Math.max(0, scrollEl.scrollLeft + normalizeWheelDelta(event));
      syncRulerScroll();
    }
  }

  $effect(() => attachNonPassiveWheel(scrollEl, onWheel));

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

  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, px)));
  const gridTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec).filter((t) => t.sec > 0));
  const playheadX = $derived((studio.playheadUs / 1_000_000) * px);
  const menuClip = $derived(menu ? audio.clipById(menu.clipId) : null);

  function setRowFlag(kind: 'voice' | 'music' | 'effects', flag: 'muted' | 'solo' | 'locked'): void {
    const current = audio.rowFlags?.[kind];
    void audio.setTrackFlags(kind, { [flag]: !current?.[flag] });
  }
</script>

<section class="studio-timeline is-fill tl-shell" bind:this={rootEl} style="--tl-head-w:{headWidth}px;">
  <StudioChronologiesStrip summary={studio.activeComp ? `${studio.activeComp.name} · ${clips.length} clip(s) audio` : undefined} />
  <UnifiedTimelineToolbar
    comp={studio.activeComp}
    {fps}
    durationUs={audio.durationUs}
    onSplit={() => void studio.splitAtPlayhead()}
    onDelete={() => void studio.deleteSelectedClip(false)}
    onRippleDelete={() => void studio.deleteSelectedClip(true)}
    micAvailable={false}
    micDetail="Capture micro non raccordée dans l’atelier Audio"
    showPreviewAxis={false}
    zoomValue={px}
    zoomMin={TIMELINE_MIN_PX_PER_SEC}
    zoomMax={TIMELINE_MAX_PX_PER_SEC}
    zoomLabel={`${Math.round((px / 48) * 100)} %`}
    onZoomOut={() => timelineViewport.setPxPerSec(px / 1.35)}
    onZoomIn={() => timelineViewport.setPxPerSec(px * 1.35)}
    onZoomChange={(next) => timelineViewport.setPxPerSec(next)}
    onFit={fitZoom}
  >
    {#snippet contextualIsland()}
      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={audio.ducking.music}
        use:tooltip={{
          label: 'S’efface sous Voix (Ducking)',
          detail: audio.ducking.music ? 'Activé sur la piste Musique' : 'Désactivé · Cliquer pour activer',
        }}
        onclick={() => void audio.duckTrack('music', !audio.ducking.music)}
      >
        <Icon name="ducking" size={13} />
      </button>
      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={audio.monitor.mono}
        use:tooltip={{
          label: 'Écoute mono',
          detail: audio.monitor.mono ? 'Activée' : 'Stéréo active',
        }}
        onclick={() => void audio.setMonitor({ mono: !audio.monitor.mono })}
      >
        <Icon name="monoAudio" size={13} />
      </button>
      <button
        type="button"
        class="tl-tool-btn icon-only"
        use:tooltip={{
          label: 'Densité des pistes audio',
          detail: `Hauteur actuelle : ${rowHeight} px · Cliquer pour alterner`,
        }}
        onclick={() => audio.cycleRowHeight()}
      >
        <Icon name="rowDensity" size={13} />
      </button>
      <span
        class="tl-meter-pill"
        class:live={Boolean(audio.meter?.available)}
        use:tooltip={{
          label: audio.meter?.available ? 'Mesure audio live active' : 'Mesure audio en veille',
          detail: audio.state?.meter.notice ?? 'Lance la lecture pour mesurer le mix',
        }}
      >
        <span class="tl-meter-dot"></span>
      </span>
    {/snippet}
  </UnifiedTimelineToolbar>

  <UnifiedTimelineRuler
    cornerLabel="Pistes (5)"
    laneWidthPx={contentWidth}
    pxPerSec={px}
    {fps}
    {totalSecs}
    playheadUs={studio.playheadUs}
    markers={studio.activeComp?.timeline_markers ?? []}
    bind:rulerViewportEl
    dragActive={Boolean(drag)}
    onSeek={(us) => audio.seek(us)}
    onDeleteMarker={(id) => void studio.deleteMarker(id)}
  />

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="tl-tracks-scroll audio-scroll"
    class:split-mode={studio.toolMode === 'split'}
    bind:this={scrollEl}
    onscroll={syncRulerScroll}
    ondragover={(e) => {
      if (e.dataTransfer?.types.includes('Files')) {
        e.preventDefault();
        e.dataTransfer.dropEffect = 'copy';
      }
    }}
    ondrop={(e) => {
      if (e.dataTransfer?.files && e.dataTransfer.files.length > 0 && contentEl) {
        e.preventDefault();
        const rect = contentEl.getBoundingClientRect();
        const x = Math.max(0, e.clientX - rect.left);
        const dropUs = Math.round((x / Math.max(1, px)) * 1_000_000);
        void studio.importDroppedFiles(e.dataTransfer.files, { startUs: dropUs, insertOnTimeline: true });
      }
    }}
  >
    <div class="tl-tracks-canvas" style={`width:calc(var(--tl-head-w, 172px) + ${contentWidth}px);`}>
      <div class="tl-headers audio-headers" style={`--row-h:${rowHeight}px;`}>
        <div class="tl-header ref" style={`height:${REF_HEIGHT}px`}>V1 · Frames</div>
        <div class="tl-header cues" style={`height:${CUES_HEIGHT}px`}>Passages (repère)</div>

        <div class="tl-header track" style={`height:${rowHeight}px`}>
          <div class="track-top">
            <span class="track-label voice">Voix</span>
            <span class="track-actions">
              <button class="mini" use:tooltip={{ label: 'Ajouter une voix' }} onclick={() => audio.setLeftTab('voice')}>+ Voix</button>
              <button class="mini" class:on={audio.rowFlags?.voice?.muted} use:tooltip={{ label: 'Muet' }} onclick={() => setRowFlag('voice', 'muted')}>M</button>
              <button class="mini" class:on={audio.rowFlags?.voice?.solo} use:tooltip={{ label: 'Solo' }} onclick={() => setRowFlag('voice', 'solo')}>S</button>
              <button class="mini" class:on={audio.rowFlags?.voice?.locked} use:tooltip={{ label: 'Verrouiller' }} onclick={() => setRowFlag('voice', 'locked')}>L</button>
            </span>
          </div>
          <span class="mini-vu"><span style={`height:${meterLevel('voice') * 100}%`}></span></span>
        </div>

        <div class="tl-header track" style={`height:${rowHeight}px`}>
          <div class="track-top">
            <span class="track-label music">Musique</span>
            <span class="track-actions">
              <button class="mini" class:on={audio.rowFlags?.music?.muted} use:tooltip={{ label: 'Muet' }} onclick={() => setRowFlag('music', 'muted')}>M</button>
              <button class="mini" class:on={audio.rowFlags?.music?.solo} use:tooltip={{ label: 'Solo' }} onclick={() => setRowFlag('music', 'solo')}>S</button>
              <button class="mini" class:on={audio.rowFlags?.music?.locked} use:tooltip={{ label: 'Verrouiller' }} onclick={() => setRowFlag('music', 'locked')}>L</button>
            </span>
          </div>
          <button
            class="duck-mini"
            class:on={audio.ducking.music}
            use:tooltip={{ label: 'S’efface sous Voix' }}
            onclick={() => void audio.duckTrack('music', !audio.ducking.music)}
          >{audio.ducking.music ? 'S’efface sous Voix · ON' : 'S’efface sous Voix'}</button>
          <span class="mini-vu"><span style={`height:${meterLevel('music') * 100}%`}></span></span>
        </div>

        <div class="tl-header track" style={`height:${rowHeight}px`}>
          <div class="track-top">
            <span class="track-label effects">Effets sonores</span>
            <span class="track-actions">
              <button class="mini" class:on={audio.rowFlags?.effects?.muted} use:tooltip={{ label: 'Muet' }} onclick={() => setRowFlag('effects', 'muted')}>M</button>
              <button class="mini" class:on={audio.rowFlags?.effects?.solo} use:tooltip={{ label: 'Solo' }} onclick={() => setRowFlag('effects', 'solo')}>S</button>
              <button class="mini" class:on={audio.rowFlags?.effects?.locked} use:tooltip={{ label: 'Verrouiller' }} onclick={() => setRowFlag('effects', 'locked')}>L</button>
            </span>
          </div>
          <button
            class="duck-mini"
            class:on={audio.ducking.effects}
            use:tooltip={{ label: 'S’efface sous Voix' }}
            onclick={() => void audio.duckTrack('effects', !audio.ducking.effects)}
          >{audio.ducking.effects ? 'S’efface sous Voix · ON' : 'S’efface sous Voix'}</button>
          <span class="mini-vu"><span style={`height:${meterLevel('effects') * 100}%`}></span></span>
        </div>
      </div>

      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="tl-lanes-wrap tl-content"
        bind:this={contentEl}
        style={`width:${contentWidth}px; --row-h:${rowHeight}px;`}
        onmousedown={(event) => {
          if (event.button !== 0 || (event.target as HTMLElement).closest('.clip, .cue-block')) return;
          seekFromEvent(event);
          audio.selectClip(null);
        }}
      >
        {#each gridTicks as t (t.sec)}
          <div class="tl-gridline" style={`left:${t.sec * px}px`}></div>
        {/each}

        <div class="row ref-row" style={`height:${REF_HEIGHT}px`}>
          {#each audio.composition?.video_clips ?? [] as clip (clip.clip_id)}
            <div
              class="ref-clip"
              style={`left:${(clip.start_us / 1_000_000) * px}px;width:${Math.max(4, (clip.duration_us / 1_000_000) * px)}px;`}
              title="Référence vidéo"
            ></div>
          {/each}
        </div>

        <div class="row cues-row" style={`height:${CUES_HEIGHT}px`}>
          {#each audio.passages as passage (passage.passageId)}
            <button
              class="cue-block"
              style={`left:${(passage.startUs / 1_000_000) * px}px;width:${Math.max(6, ((passage.endUs - passage.startUs) / 1_000_000) * px)}px;`}
              title={passage.text}
              onclick={() => audio.seek(passage.startUs)}
            ></button>
          {/each}
        </div>

        {#each ['voice', 'music', 'effects'] as kind (kind)}
          {@const rowClips = clips.filter((clip) => audioKindKey(clip.kind) === kind)}
          <div class="row track-row kind-{kind}" style={`height:${rowHeight}px`}>
            {#each rowClips as clip (clip.clip_id)}
              {@const draft = draftOf(clip)}
              {@const shade = audio.treatmentFor(clip.clip_id)}
              {@const candidate = clip.voiceover_generation?.status === 'candidate'}
              {@const peaks = peaksFor(clip)}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="clip kind-{kind}"
                class:selected={studio.selectedClipId === clip.clip_id}
                class:candidate
                class:muted={shade.muted}
                style={clipStyle(clip)}
                title={`${assetName(clip)} · ${formatSeconds(clip.duration_us, 1)}s`}
                onpointerdown={(event) => {
                  if (event.button !== 0) return;
                  if (studio.toolMode === 'split') {
                    event.stopPropagation();
                    if (!contentEl) return;
                    const rect = contentEl.getBoundingClientRect();
                    const x = Math.max(0, event.clientX - rect.left);
                    const clickedUs = Math.round((x / px) * 1_000_000);
                    void studio.splitClipAtTime(clip.clip_id, clickedUs);
                    return;
                  }
                  startDrag(clip, 'move', event);
                }}
                ondblclick={(event) => {
                  event.stopPropagation();
                  if (!contentEl) return;
                  const rect = contentEl.getBoundingClientRect();
                  const x = event.clientX - rect.left;
                  const timeUs =
                    Math.round((x / px) * 1_000_000) - draft.startUs;
                  void audio.updateClip(clip.clip_id, {
                    addEnvelopeAtUs: Math.max(0, timeUs),
                  });
                }}
                oncontextmenu={(event) => {
                  event.preventDefault();
                  menu = { clipId: clip.clip_id, x: event.clientX, y: event.clientY };
                }}
              >
                {#if audio.waveformUrl(clip)}
                  <div
                    class="wave"
                    style={`background-image:url('${audio.waveformUrl(clip)}')`}
                  ></div>
                {:else if peaks}
                  <svg class="wave-svg" viewBox={`0 0 ${peaks.length} 40`} preserveAspectRatio="none" aria-hidden="true">
                    <path d={buildWaveformPath(peaks, 40)} />
                  </svg>
                {/if}
                <div class="clip-title">
                  {#if shade.anchor}<span class="anchor-icon" title="Ancré">⚓</span>{/if}
                  <span class="clip-name">{assetName(clip)}</span>
                  <span class="clip-gain mono">
                    {shade.ducking ? 'DUCK · ' : ''}{formatSeconds(clip.duration_us, 1)}s
                  </span>
                </div>
                <div class="fade fade-in" style={`width:${(draft.fadeInUs / draft.durationUs) * 100}%`}></div>
                <div class="fade fade-out" style={`width:${(draft.fadeOutUs / draft.durationUs) * 100}%`}></div>
                {#if studio.toolMode !== 'split'}
                  <div
                    class="handle left"
                    title="Rogner le début"
                    onpointerdown={(event) => startDrag(clip, 'trim-left', event)}
                  ></div>
                  <div
                    class="handle right"
                    title="Rogner la fin"
                    onpointerdown={(event) => startDrag(clip, 'trim-right', event)}
                  ></div>
                  <div
                    class="fade-handle fi"
                    title="Fondu d’entrée"
                    style={`left:${(draft.fadeInUs / draft.durationUs) * 100}%`}
                    onpointerdown={(event) => startDrag(clip, 'fade-in', event)}
                  ></div>
                  <div
                    class="fade-handle fo"
                    title="Fondu de sortie"
                    style={`right:${(draft.fadeOutUs / draft.durationUs) * 100}%`}
                    onpointerdown={(event) => startDrag(clip, 'fade-out', event)}
                  ></div>
                {/if}
                {#each pointsOf(clip) as point, index (index)}
                  <button
                    class="env-point"
                    title={`Enveloppe ${point.gain.toFixed(2)}`}
                    style={`left:${(point.time_us / draft.durationUs) * 100}%;bottom:${point.gain * 100}%`}
                    onpointerdown={(event) => startEnvelopeDrag(clip, index, event)}
                  ></button>
                {/each}
              </div>
            {/each}
            {#if rowClips.length === 0}
              <div class="row-empty muted">
                {kind === 'voice' ? 'Aucune voix · + Voix dans l’en-tête' : kind === 'music' ? 'Aucune musique' : 'Aucun effet sonore'}
              </div>
            {/if}
          </div>
        {/each}

        <div class="tl-playhead" style={`left:${playheadX}px;`}></div>
      </div>
    </div>
  </div>
</section>

{#if menu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="tl-menu-scrim" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div
    class="tl-menu"
    style={`left:${menu.x}px;top:${menu.y}px;`}
  >
    {#if menuClip}
      <button class="menu-item" onclick={() => {
        audio.seek(menuClip.start_us);
        menu = null;
      }}>Sauter au curseur</button>
      {#if menuClip.voiceover_generation?.status === 'candidate'}
        <button class="menu-item" onclick={() => {
          void audio.candidateAction(menuClip.clip_id, 'validate');
          menu = null;
        }}>Valider la prise</button>
        <button class="menu-item danger" onclick={() => {
          void audio.candidateAction(menuClip.clip_id, 'reject');
          menu = null;
        }}>Rejeter la prise</button>
      {/if}
      <div class="menu-sep">Changer de type</div>
      {#each [
        { id: 'voice', label: 'Voix' },
        { id: 'music', label: 'Musique' },
        { id: 'effect', label: 'SFX' },
      ] as option (option.id)}
        <button class="menu-item" onclick={() => {
          void audio.updateClip(menuClip.clip_id, { kind: option.id as 'voice' | 'music' | 'effect' });
          menu = null;
        }}>→ {option.label}</button>
      {/each}
      <div class="menu-sep"></div>
      <button class="menu-item danger" onclick={() => {
        studio.selectClip(menuClip.clip_id);
        void studio.deleteSelectedClip(false);
        menu = null;
      }}>Supprimer</button>
      <div class="menu-sep">
        {kindLabel(audioKindKey(menuClip.kind))} · {formatTimecode(menuClip.start_us)}
      </div>
    {/if}
  </div>
{/if}

<style>
  .tl-shell {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    font-size: 11px;
  }
  .audio-headers {
    flex-direction: column;
  }
  .tl-header {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 10px 0 8px;
    box-sizing: border-box;
    border-bottom: 1px solid var(--separator);
    font-size: 10px;
    color: var(--text-secondary);
    position: relative;
  }
  .tl-header.ref,
  .tl-header.cues {
    font-size: 9.5px;
    color: var(--text-muted);
  }
  .tl-header.track {
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    gap: 3px;
    padding-right: 12px;
  }
  .track-top {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }
  .track-label {
    font-weight: 700;
    color: var(--text-primary);
    font-size: 10.5px;
  }
  .track-label.voice { color: #147568; }
  .track-label.music { color: #6846a6; }
  .track-label.effects { color: #a45c00; }
  :global([data-theme="dark"]) .track-label.voice { color: #50c8b4; }
  :global([data-theme="dark"]) .track-label.music { color: #a78bfa; }
  :global([data-theme="dark"]) .track-label.effects { color: #f6c168; }
  .track-actions {
    display: flex;
    gap: 2px;
  }
  .mini {
    min-width: 16px;
    height: 16px;
    padding: 0 3px;
    border-radius: 3px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 8.5px;
    cursor: pointer;
  }
  .mini.on {
    color: var(--accent-fg);
    background: var(--accent);
    border-color: transparent;
  }
  .duck-mini {
    font-size: 8.5px;
    padding: 0 5px;
    height: 15px;
    border-radius: 3px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-muted);
    cursor: pointer;
  }
  .duck-mini.on {
    color: var(--accent-fg);
    background: var(--accent);
    border-color: transparent;
  }
  .mini-vu {
    width: 4px;
    height: calc(100% - 6px);
    position: absolute;
    right: 2px;
    top: 3px;
    background: var(--bg-surface-hover);
    border-radius: 2px;
    display: flex;
    align-items: flex-end;
    overflow: hidden;
  }
  .mini-vu span {
    display: block;
    width: 100%;
    background: linear-gradient(to top, #4cc38a, #e6c34a, #e06c75);
  }
  .tl-content {
    position: relative;
    min-height: 100%;
  }
  .row {
    position: relative;
    box-sizing: border-box;
    border-bottom: 1px solid var(--separator);
  }
  .ref-clip {
    position: absolute;
    top: 5px;
    height: 18px;
    border-radius: 3px;
    background: rgba(120, 170, 220, 0.28);
    border: 1px solid rgba(120, 170, 220, 0.5);
  }
  .cue-block {
    position: absolute;
    top: 8px;
    height: 15px;
    border-radius: 3px;
    border: 1px solid rgba(217, 160, 48, 0.55);
    background: rgba(240, 202, 92, 0.24);
    cursor: pointer;
    padding: 0;
  }
  .track-row.kind-voice {
    background: color-mix(in srgb, #208a7a 6%, transparent);
  }
  .track-row.kind-music {
    background: color-mix(in srgb, #8c78dc 6%, transparent);
  }
  .track-row.kind-effects {
    background: color-mix(in srgb, #dca03c 6%, transparent);
  }
  .clip {
    position: absolute;
    top: 3px;
    bottom: 3px;
    border-radius: 5px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    overflow: hidden;
    cursor: grab;
    user-select: none;
  }
  .clip.kind-voice {
    border-color: rgba(20, 117, 104, 0.55);
    background: rgba(80, 200, 180, 0.18);
  }
  .clip.kind-music {
    border-color: rgba(104, 70, 166, 0.55);
    background: rgba(140, 120, 220, 0.18);
  }
  .clip.kind-effects {
    border-color: rgba(164, 92, 0, 0.55);
    background: rgba(220, 160, 60, 0.18);
  }
  .clip.selected {
    border-color: var(--accent);
    box-shadow:
      inset 0 0 0 2px #ffffff,
      0 0 0 2.5px var(--accent),
      0 4px 14px color-mix(in srgb, var(--accent) 42%, transparent);
    filter: brightness(1.08);
    z-index: 8;
  }
  .clip.selected .clip-title {
    background: color-mix(in srgb, var(--accent) 24%, var(--bg-panel));
    font-weight: 700;
  }
  .clip.selected .handle.left,
  .clip.selected .handle.right {
    background: color-mix(in srgb, var(--accent) 65%, transparent);
  }
  .clip.candidate {
    border-style: dashed;
    border-color: var(--warning);
  }
  .clip.muted {
    opacity: 0.45;
  }
  .wave {
    position: absolute;
    inset: 0;
    background-size: 100% 100%;
    background-repeat: no-repeat;
    opacity: 0.45;
    pointer-events: none;
  }
  .wave-svg {
    position: absolute;
    left: 0;
    right: 0;
    top: 15px;
    bottom: 1px;
    width: 100%;
    height: calc(100% - 16px);
    pointer-events: none;
    z-index: 1;
  }
  .clip.kind-voice .wave-svg path { fill: #147568; opacity: 0.72; }
  .clip.kind-music .wave-svg path { fill: #6846a6; opacity: 0.72; }
  .clip.kind-effects .wave-svg path { fill: #a45c00; opacity: 0.72; }
  :global([data-theme="dark"]) .clip.kind-voice .wave-svg path { fill: #6ee7d2; opacity: 0.78; }
  :global([data-theme="dark"]) .clip.kind-music .wave-svg path { fill: #b4a2f8; opacity: 0.78; }
  :global([data-theme="dark"]) .clip.kind-effects .wave-svg path { fill: #f6c168; opacity: 0.78; }
  .clip-title {
    position: relative;
    z-index: 2;
    height: 16px;
    padding: 0 5px;
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 9.5px;
    font-weight: 600;
    color: var(--text-primary);
    background: color-mix(in srgb, var(--bg-panel) 72%, transparent);
    white-space: nowrap;
    overflow: hidden;
    pointer-events: none;
  }
  .clip-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .clip-gain {
    margin-left: auto;
    font-size: 8.5px;
    color: var(--text-secondary);
  }
  .anchor-icon {
    font-size: 9px;
    color: var(--warning);
  }
  .fade {
    position: absolute;
    top: 0;
    bottom: 0;
    background: rgba(0, 0, 0, 0.25);
    pointer-events: none;
    z-index: 1;
  }
  .fade-in {
    left: 0;
    clip-path: polygon(0 0, 100% 100%, 0 100%);
  }
  .fade-out {
    right: 0;
    clip-path: polygon(100% 0, 100% 100%, 0 100%);
  }
  .fade-handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 4px;
    margin-left: -2px;
    background: var(--accent);
    opacity: 0.55;
    cursor: ew-resize;
    z-index: 3;
  }
  .fade-handle.fo {
    margin-left: 0;
    margin-right: -2px;
  }
  .handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 6px;
    z-index: 4;
    cursor: ew-resize;
  }
  .handle.left {
    left: 0;
  }
  .handle.right {
    right: 0;
  }
  .env-point {
    position: absolute;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    padding: 0;
    border: 1px solid #fff;
    background: var(--accent);
    transform: translate(-50%, 50%);
    z-index: 5;
    cursor: ns-resize;
  }
  .row-empty {
    position: absolute;
    left: 8px;
    top: 50%;
    transform: translateY(-50%);
    font-size: 9.5px;
    pointer-events: none;
  }
  .tl-menu-scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
  }
  .tl-menu {
    position: fixed;
    z-index: 61;
    min-width: 168px;
    padding: 4px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--bg-panel);
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .menu-item {
    text-align: left;
    background: none;
    border: none;
    color: var(--text-primary);
    padding: 5px 7px;
    border-radius: 5px;
    font-size: 11px;
    cursor: pointer;
  }
  .menu-item:hover {
    background: var(--bg-surface-hover);
  }
  .menu-item.danger {
    color: var(--error);
  }
  .menu-sep {
    padding: 3px 7px;
    font-size: 9px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }
</style>
