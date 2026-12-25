<script lang="ts">
  import type { ExtendedComposition, UnifiedClipRef } from '../../../lib/studio.svelte';
  import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
  import { resolveTimelinePalette } from './timelineCanvasTheme';

  let {
    comp,
    allClips,
    durationUs,
    playheadUs,
    pxPerSec,
    scrollLeftPx,
    viewportWidthPx,
    displayedWorkArea,
    onSetScrollLeft,
    onZoomWindow,
  }: {
    comp: ExtendedComposition;
    allClips: UnifiedClipRef[];
    durationUs: number;
    playheadUs: number;
    pxPerSec: number;
    scrollLeftPx: number;
    viewportWidthPx: number;
    displayedWorkArea: { inUs: number | null; outUs: number | null };
    onSetScrollLeft: (px: number) => void;
    onZoomWindow: (nextPxPerSec: number, nextScrollLeftPx: number) => void;
  } = $props();

  let wrapEl = $state<HTMLDivElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let barWidthPx = $state(600);
  let drag = $state<{
    mode: 'pan' | 'resize-left' | 'resize-right';
    startX: number;
    origStartSec: number;
    origEndSec: number;
  } | null>(null);

  const totalSec = $derived(Math.max(10, Math.ceil(durationUs / 1_000_000) + 4));
  const safeVpPx = $derived(Math.max(60, viewportWidthPx));
  const viewStartSec = $derived(Math.max(0, Math.min(totalSec, scrollLeftPx / Math.max(0.5, pxPerSec))));
  const viewSpanSec = $derived(Math.max(0.5, safeVpPx / Math.max(0.5, pxPerSec)));
  const viewEndSec = $derived(Math.min(totalSec, viewStartSec + viewSpanSec));

  const lensLeftPct = $derived(Math.max(0, Math.min(100, (viewStartSec / totalSec) * 100)));
  const lensWidthPct = $derived(
    Math.max(2.2, Math.min(100 - lensLeftPct, ((viewEndSec - viewStartSec) / totalSec) * 100)),
  );

  $effect(() => {
    if (!wrapEl) return;
    barWidthPx = Math.max(120, Math.round(wrapEl.clientWidth));
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w && w > 0) barWidthPx = Math.max(120, Math.round(w));
    });
    ro.observe(wrapEl);
    return () => ro.disconnect();
  });

  $effect(() => {
    const canvas = canvasEl;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const w = barWidthPx;
    const h = 20;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const palette = resolveTimelinePalette(canvas);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = palette.bgCanvas;
    ctx.fillRect(0, 0, w, h);

    if (
      displayedWorkArea.inUs !== null &&
      displayedWorkArea.outUs !== null &&
      displayedWorkArea.outUs > displayedWorkArea.inUs
    ) {
      const wx0 = (displayedWorkArea.inUs / 1_000_000 / totalSec) * w;
      const wx1 = (displayedWorkArea.outUs / 1_000_000 / totalSec) * w;
      ctx.fillStyle = palette.trackText;
      ctx.globalAlpha = 0.2;
      ctx.fillRect(wx0, 0, Math.max(2, wx1 - wx0), h);
      ctx.globalAlpha = 1;
    }

    const trackCount = Math.max(1, comp.tracks.length);
    const trackIndex = new Map(comp.tracks.map((t, i) => [t.track_id, i]));
    const rowH = Math.max(2, (h - 4) / trackCount);
    for (const clip of allClips) {
      const idx = trackIndex.get(clip.trackId) ?? 0;
      const cx0 = (clip.startUs / 1_000_000 / totalSec) * w;
      const cw = Math.max(1.5, (clip.durationUs / 1_000_000 / totalSec) * w);
      const cy = 2 + idx * rowH;
      ctx.fillStyle =
        clip.kind === 'audio'
          ? palette.trackAudio
          : clip.kind === 'text'
            ? palette.trackText
            : clip.kind === 'graphic' || clip.kind === 'quiz'
              ? palette.trackTemplate
              : palette.trackVideo;
      ctx.globalAlpha = 0.78;
      ctx.fillRect(cx0, cy, cw, Math.max(1.5, rowH - 0.5));
    }

    ctx.globalAlpha = 0.9;
    ctx.fillStyle = palette.warning;
    for (const mk of comp.timeline_markers ?? []) {
      const mx = (mk.time_us / 1_000_000 / totalSec) * w;
      ctx.fillRect(mx - 0.75, 0, 1.5, h);
    }

    const px = Math.max(0, Math.min(w, (playheadUs / 1_000_000 / totalSec) * w));
    ctx.globalAlpha = 1;
    ctx.fillStyle = palette.accent;
    ctx.fillRect(px - 0.75, 0, 1.5, h);
  });

  function beginDrag(mode: 'pan' | 'resize-left' | 'resize-right', e: PointerEvent): void {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    drag = { mode, startX: e.clientX, origStartSec: viewStartSec, origEndSec: viewEndSec };
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  }

  function moveDrag(e: PointerEvent): void {
    if (!drag) return;
    const dxSec = ((e.clientX - drag.startX) / Math.max(1, barWidthPx)) * totalSec;
    if (drag.mode === 'pan') {
      const span = drag.origEndSec - drag.origStartSec;
      const nextStart = Math.max(0, Math.min(totalSec - span, drag.origStartSec + dxSec));
      onSetScrollLeft(nextStart * pxPerSec);
      return;
    }
    const minSpanSec = Math.max(0.5, safeVpPx / 800);
    if (drag.mode === 'resize-left') {
      const nextStart = Math.max(0, Math.min(drag.origEndSec - minSpanSec, drag.origStartSec + dxSec));
      const nextSpan = Math.max(minSpanSec, drag.origEndSec - nextStart);
      const nextPx = timelineViewport.setPxPerSec(safeVpPx / nextSpan);
      onZoomWindow(nextPx, nextStart * nextPx);
    } else {
      const nextEnd = Math.min(totalSec, Math.max(drag.origStartSec + minSpanSec, drag.origEndSec + dxSec));
      const nextSpan = Math.max(minSpanSec, nextEnd - drag.origStartSec);
      const nextPx = timelineViewport.setPxPerSec(safeVpPx / nextSpan);
      onZoomWindow(nextPx, drag.origStartSec * nextPx);
    }
  }

  function endDrag(): void {
    drag = null;
  }

  function handleBarClick(e: MouseEvent): void {
    if (drag || !wrapEl) return;
    if ((e.target as HTMLElement).closest('.tl-overview-lens')) return;
    const rect = wrapEl.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
    const targetSec = ratio * totalSec;
    const nextStart = Math.max(0, Math.min(totalSec - viewSpanSec, targetSec - viewSpanSec / 2));
    onSetScrollLeft(nextStart * pxPerSec);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="tl-overview-bar"
  bind:this={wrapEl}
  onclick={handleBarClick}
  onpointermove={moveDrag}
  onpointerup={endDrag}
  onpointercancel={endDrag}
  title="Vue d’ensemble de la timeline — glisser la fenêtre pour défiler, étirer les bords pour zoomer"
>
  <canvas class="tl-overview-canvas" bind:this={canvasEl}></canvas>
  <div
    class="tl-overview-lens"
    class:dragging={Boolean(drag)}
    style="left:{lensLeftPct}%; width:{lensWidthPct}%;"
    onpointerdown={(e) => beginDrag('pan', e)}
  >
    <span class="tl-overview-handle left" onpointerdown={(e) => beginDrag('resize-left', e)}></span>
    <span class="tl-overview-handle right" onpointerdown={(e) => beginDrag('resize-right', e)}></span>
  </div>
</div>
